use crate::content::operators::{Operator, TextElement};
use crate::error::Result;
use crate::object::Object;
use crate::parser::parse_object;
use nom::bytes::complete::take_while1;
use nom::character::complete::multispace0;
use nom::IResult;
use nom::Parser;
use smallvec::SmallVec;
use std::collections::HashMap;

mod budget;
mod ctm_prescan;
mod fast_operands;
mod fast_text;
mod filtered_streams;
mod full_parser;
mod inline_images;
mod raw_scanner;
mod streaming_text;
mod text_regions;

use budget::*;
use ctm_prescan::*;
use fast_operands::*;
use fast_text::*;
use filtered_streams::*;
use full_parser::*;
use inline_images::*;
use raw_scanner::*;
use streaming_text::*;
use text_regions::*;

pub fn set_max_ops_per_stream(limit: Option<usize>) -> Option<usize> {
    let new = limit.unwrap_or(0);
    let prev = MAX_OPERATORS_OVERRIDE.swap(new, std::sync::atomic::Ordering::SeqCst);
    if prev == 0 {
        None
    } else {
        Some(prev)
    }
}

pub fn parse_content_stream(data: &[u8]) -> Result<Vec<Operator>> {
    let operators = parse_content_stream_uncounted(data)?;
    crate::metrics::record_content_operators(operators.len());
    crate::budget::check_operator_growth(operators.len())?;
    Ok(operators)
}

pub fn parse_content_stream_paths_only(data: &[u8]) -> Result<Vec<Operator>> {
    let operators = parse_content_stream_paths_only_uncounted(data)?;
    crate::metrics::record_content_operators(operators.len());
    crate::budget::check_operator_growth(operators.len())?;
    Ok(operators)
}

pub fn parse_content_stream_text_only(data: &[u8]) -> Result<Vec<Operator>> {
    let operators = parse_content_stream_text_only_uncounted(data)?;
    crate::metrics::record_content_operators(operators.len());
    crate::budget::check_operator_growth(operators.len())?;
    Ok(operators)
}

#[derive(Debug)]
struct PrescanState {
    ctm: (f32, f32, f32, f32, f32, f32),

    font: Option<(String, f32)>,
}

#[derive(Debug)]
enum PrescanResult {
    Empty,

    Regions(Vec<(usize, usize)>),

    RegionsWithCtm {
        regions: Vec<(usize, usize)>,

        region_states: Vec<PrescanState>,
    },
}

impl PrescanResult {
    #[cfg(test)]
    fn regions(&self) -> &[(usize, usize)] {
        match self {
            PrescanResult::Empty => &[],
            PrescanResult::Regions(r) => r,
            PrescanResult::RegionsWithCtm { regions, .. } => regions,
        }
    }
}

pub fn parse_and_execute_text_only<F>(data: &[u8], mut handler: F) -> Result<()>
where
    F: FnMut(Operator) -> Result<()>,
{
    if data.len() > 256 * 1024 {
        if let Some(result) = prescan_text_regions(data) {
            match result {
                PrescanResult::Empty => return Ok(()),
                PrescanResult::Regions(regions) => {
                    for (start, end) in &regions {
                        parse_region_text_only(&data[*start..*end], &mut handler)?;
                    }
                    return Ok(());
                }
                PrescanResult::RegionsWithCtm {
                    regions,
                    region_states,
                } => {
                    for (i, (start, end)) in regions.iter().enumerate() {
                        let state = &region_states[i];
                        let (a, b, c, d, e, f) = state.ctm;
                        handler(Operator::SaveState)?;
                        handler(Operator::Cm { a, b, c, d, e, f })?;
                        if let Some((ref font_name, font_size)) = state.font {
                            handler(Operator::Tf {
                                font: font_name.clone(),
                                size: font_size,
                            })?;
                        }
                        parse_region_text_only(&data[*start..*end], &mut handler)?;
                        handler(Operator::RestoreState)?;
                    }
                    return Ok(());
                }
            }
        }
    }

    let mut input = data;
    let mut consecutive_errors: usize = 0;
    let mut inside_text = false;
    let mut op_count: usize = 0;

    while !input.is_empty() {
        while !input.is_empty() && input[0].is_ascii_whitespace() {
            input = &input[1..];
        }
        if input.is_empty() {
            break;
        }

        if op_count >= effective_max_operators() {
            push_operator_cap_warning();
            break;
        }

        if inside_text {
            if let Some((rest, op)) = parse_text_operator_fast(input) {
                if matches!(op, Operator::EndText) {
                    inside_text = false;
                }
                handler(op)?;
                op_count += 1;
                input = rest;
                consecutive_errors = 0;
            } else {
                match parse_operator_with_operands(input) {
                    Ok((rest, op)) => {
                        if matches!(op, Operator::EndText) {
                            inside_text = false;
                        }
                        handler(op)?;
                        op_count += 1;
                        input = rest;
                        consecutive_errors = 0;
                    }
                    Err(_) => {
                        consecutive_errors += 1;
                        if consecutive_errors >= MAX_CONSECUTIVE_ERRORS {
                            log::warn!(
                                "Content stream had {} consecutive parse errors, bailing out ({} bytes remaining)",
                                MAX_CONSECUTIVE_ERRORS,
                                input.len()
                            );
                            break;
                        }
                        if input.len() > 1 {
                            input = &input[1..];
                        } else {
                            break;
                        }
                    }
                }
            }
        } else {
            match scan_graphics_region(input, &mut consecutive_errors) {
                ScanResult::EndOfData => break,
                ScanResult::FoundBT { rest } => {
                    handler(Operator::BeginText)?;
                    op_count += 1;
                    input = rest;
                    inside_text = true;
                }
                ScanResult::InlineImage { rest } => match parse_inline_image(rest) {
                    Ok((rest2, _)) => input = rest2,
                    Err(_) => input = rest,
                },
                ScanResult::NeedFullParse {
                    operand_start,
                    after_op,
                } => match parse_operator_with_operands(operand_start) {
                    Ok((rest2, op)) => {
                        handler(op)?;
                        op_count += 1;
                        input = rest2;
                    }
                    Err(_) => input = after_op,
                },
                ScanResult::DeferredThenText {
                    deferred_start,
                    trigger_start,
                } => {
                    let mut remaining = deferred_start;
                    while remaining.len() > trigger_start.len() {
                        match parse_operator_with_operands(remaining) {
                            Ok((rest2, op)) => {
                                handler(op)?;
                                op_count += 1;
                                remaining = rest2;
                            }
                            Err(_) => {
                                if remaining.len() > 1 {
                                    remaining = &remaining[1..];
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                    input = trigger_start;
                    consecutive_errors = 0;
                }
                ScanResult::SimpleOp { op, rest } => {
                    handler(op)?;
                    op_count += 1;
                    input = rest;
                }
                ScanResult::TooManyErrors { remaining } => {
                    log::warn!(
                        "Content stream had {} consecutive parse errors, bailing out ({} bytes remaining)",
                        MAX_CONSECUTIVE_ERRORS,
                        remaining.len()
                    );
                    break;
                }
            }
        }
    }

    Ok(())
}

pub fn parse_content_stream_images_only(data: &[u8]) -> Result<Vec<Operator>> {
    let operators = parse_content_stream_images_only_uncounted(data)?;
    crate::metrics::record_content_operators(operators.len());
    crate::budget::check_operator_growth(operators.len())?;
    Ok(operators)
}

enum ScanResult<'a> {
    EndOfData,

    FoundBT {
        rest: &'a [u8],
    },

    InlineImage {
        rest: &'a [u8],
    },

    NeedFullParse {
        operand_start: &'a [u8],
        after_op: &'a [u8],
    },

    DeferredThenText {
        deferred_start: &'a [u8],
        trigger_start: &'a [u8],
    },

    SimpleOp {
        op: Operator,
        rest: &'a [u8],
    },

    TooManyErrors {
        remaining: &'a [u8],
    },
}

enum FastOperand {
    Number(f32),

    StringBytes(Vec<u8>),

    Name(String),

    TextArray(Vec<TextElement>),
}

#[cfg(test)]
mod tests;
