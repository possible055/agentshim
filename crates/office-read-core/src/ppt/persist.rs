use std::collections::{HashMap, HashSet};

use super::records::{
    RT_CURRENT_USER_ATOM, RT_PERSIST_DIRECTORY_ATOM, RT_USER_EDIT_ATOM, RecordHeader, RecordIter,
};
use super::{PptError, Result};

const MAX_EDIT_CHAIN_LEN: usize = 4096;

#[derive(Debug, Default, Clone)]
pub struct PersistDirectory {
    offsets: HashMap<u32, u32>,

    pub doc_persist_id: u32,
}

impl PersistDirectory {
    pub fn resolve(&self, persist_id: u32) -> Option<usize> {
        self.offsets.get(&persist_id).map(|&o| o as usize)
    }
}

pub fn build(stream: &[u8], current_user: Option<&[u8]>) -> Result<Option<PersistDirectory>> {
    let current_start = current_user
        .and_then(offset_to_current_edit)
        .filter(|&off| user_edit_atom_at(stream, off).is_some());
    let start = match current_start {
        Some(start) => Some(start),
        None => find_latest_user_edit_atom(stream)?,
    };
    let Some(start) = start else {
        return Ok(None);
    };

    let mut dir = PersistDirectory::default();
    let mut offset = Some(start);
    let mut seen = HashSet::new();
    let mut doc_persist_id = None;

    for _ in 0..MAX_EDIT_CHAIN_LEN {
        crate::budget::check_cancelled().map_err(map_budget_error)?;
        let Some(off) = offset else { break };
        if !seen.insert(off) {
            return Err(PptError::Corrupted("cyclic edit chain".to_owned()));
        }

        let edit = user_edit_atom_at(stream, off)
            .ok_or_else(|| PptError::Corrupted("invalid edit chain offset".to_owned()))?;
        if doc_persist_id.is_none() {
            doc_persist_id = Some(edit.doc_persist_id_ref);
        }

        let entries = persist_directory_entries_at(stream, edit.offset_persist_directory)?
            .ok_or_else(|| PptError::Corrupted("invalid persist directory".to_owned()))?;
        for (id, off) in entries {
            crate::budget::charge_ppt_item("office_ppt_persist_entries")
                .map_err(map_budget_error)?;
            dir.offsets.entry(id).or_insert(off);
        }

        offset = if edit.offset_last_edit == 0 {
            None
        } else {
            Some(edit.offset_last_edit as usize)
        };
    }

    if offset.is_some() {
        return Err(PptError::ResourceLimit {
            resource: "office_ppt_edit_chain",
            limit: MAX_EDIT_CHAIN_LEN as u64,
            observed: MAX_EDIT_CHAIN_LEN as u64 + 1,
        });
    }

    dir.doc_persist_id = doc_persist_id.unwrap_or(1);
    Ok(Some(dir))
}

struct UserEditAtom {
    offset_last_edit: u32,
    offset_persist_directory: u32,
    doc_persist_id_ref: u32,
}

fn user_edit_atom_at(stream: &[u8], offset: usize) -> Option<UserEditAtom> {
    let header_bytes = stream.get(offset..offset + 8)?;
    let header = RecordHeader::parse(header_bytes).ok()?;
    if header.rec_type != RT_USER_EDIT_ATOM || header.is_container() {
        return None;
    }
    let body_start = offset + 8;
    let body_end = body_start
        .saturating_add(header.rec_len as usize)
        .min(stream.len());
    let body = stream.get(body_start..body_end)?;
    if body.len() < 20 {
        return None;
    }
    Some(UserEditAtom {
        offset_last_edit: u32::from_le_bytes([body[8], body[9], body[10], body[11]]),
        offset_persist_directory: u32::from_le_bytes([body[12], body[13], body[14], body[15]]),
        doc_persist_id_ref: u32::from_le_bytes([body[16], body[17], body[18], body[19]]),
    })
}

fn offset_to_current_edit(current_user: &[u8]) -> Option<usize> {
    let header = RecordHeader::parse(current_user.get(0..8)?).ok()?;
    if header.rec_type != RT_CURRENT_USER_ATOM || header.is_container() {
        return None;
    }
    let body = current_user.get(8..)?;
    let field = body.get(8..12)?;
    Some(u32::from_le_bytes([field[0], field[1], field[2], field[3]]) as usize)
}

fn persist_directory_entries_at(stream: &[u8], offset: u32) -> Result<Option<Vec<(u32, u32)>>> {
    let offset = offset as usize;
    let Some(header_bytes) = stream.get(offset..offset.saturating_add(8)) else {
        return Ok(None);
    };
    let header = RecordHeader::parse(header_bytes)?;
    if header.rec_type != RT_PERSIST_DIRECTORY_ATOM || header.is_container() {
        return Ok(None);
    }
    let body_start = offset + 8;
    let body_end = body_start
        .saturating_add(header.rec_len as usize)
        .min(stream.len());
    let Some(body) = stream.get(body_start..body_end) else {
        return Ok(None);
    };

    let mut entries = Vec::new();
    let mut pos = 0usize;
    while pos + 4 <= body.len() {
        crate::budget::check_cancelled().map_err(map_budget_error)?;
        let word = u32::from_le_bytes([body[pos], body[pos + 1], body[pos + 2], body[pos + 3]]);
        let persist_id = word & 0x000F_FFFF;
        let c_persist = (word >> 20) as usize;
        pos += 4;

        for i in 0..c_persist {
            let Some(chunk) = body.get(pos..pos + 4) else {
                return Err(PptError::Corrupted(
                    "truncated persist directory entry".to_owned(),
                ));
            };
            crate::budget::check_model_items(
                "office_ppt_persist_entries",
                entries.len().saturating_add(1),
            )
            .map_err(map_budget_error)?;
            let off = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            entries.push((persist_id.wrapping_add(i as u32), off));
            pos += 4;
        }
    }
    if pos != body.len() {
        return Err(PptError::Corrupted(
            "truncated persist directory header".to_owned(),
        ));
    }
    Ok(Some(entries))
}

fn find_latest_user_edit_atom(stream: &[u8]) -> Result<Option<usize>> {
    let mut latest = None;
    for rec in RecordIter::new(stream) {
        let rec = rec?;
        if rec.header.rec_type == RT_USER_EDIT_ATOM && !rec.header.is_container() {
            latest = Some(rec.offset);
        }
    }
    Ok(latest)
}

fn map_budget_error(error: crate::OfficeReadError) -> PptError {
    match error {
        crate::OfficeReadError::ResourceLimit {
            resource,
            limit,
            observed,
        } => PptError::ResourceLimit {
            resource,
            limit,
            observed,
        },
        crate::OfficeReadError::Cancelled => PptError::Cancelled,
        crate::OfficeReadError::Io(error) => PptError::Io(error),
        crate::OfficeReadError::Invalid { .. } | crate::OfficeReadError::Unsupported { .. } => {
            PptError::Corrupted("resource validation failed".to_owned())
        }
    }
}
