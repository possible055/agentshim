use super::*;

impl PdfDocument {
    #[allow(clippy::wrong_self_convention)]
    pub fn to_markdown(
        &self,
        page_index: usize,
        options: &crate::converters::ConversionOptions,
    ) -> Result<String> {
        self.to_markdown_inner(page_index, options)
    }

    fn to_markdown_inner(
        &self,
        page_index: usize,
        options: &crate::converters::ConversionOptions,
    ) -> Result<String> {
        if self.is_encrypted_unreadable() {
            log::warn!("PDF is encrypted and could not be decrypted; returning empty markdown");
            return Ok(String::new());
        }
        let mut base_spans = Self::apply_region_filters(self.extract_spans(page_index)?, options);

        if options.strip_running_headers_footers {
            let repeated = self.repeated_running_head_foot(0.6);
            if !repeated.is_empty() {
                let media_h = self
                    .get_page_media_box(page_index)
                    .map(|m| m.3)
                    .unwrap_or(792.0);
                base_spans.retain(|s| !Self::is_running_head_foot(s, media_h, &repeated));
            }
        }

        if let Some(vertical) = Self::try_assemble_vertical_cjk(&base_spans) {
            return Ok(vertical);
        }

        let two_col_prose = Self::prose_two_column_gutter(&base_spans).is_some();
        let tables = if options.extract_tables && !two_col_prose {
            self.extract_page_tables(page_index, &base_spans, options, true)
        } else {
            Vec::new()
        };

        let mut spans = base_spans;
        if options.include_form_fields {
            spans.extend(self.extract_widget_spans(page_index));
        }
        if let Some(coalesced) = Self::coalesce_gutter_crossing_runs(&spans) {
            spans = coalesced;
        }

        let prose_reordered = Self::reorder_two_column_prose(&mut spans);

        let sidebar_reordered = if !prose_reordered {
            if let Some(ordered) = Self::sidebar_body_reading_order(&spans) {
                spans = ordered;
                true
            } else {
                false
            }
        } else {
            false
        };

        let pipeline_config = TextPipelineConfig::from_conversion_options(options);

        let (mcid_order, mcid_to_role, mcid_to_block_id, mcid_preformatted) = {
            let cached_tree = self.struct_tree_trustworthy();

            if let Some(ref struct_tree) = cached_tree {
                if self.structure_content_cache.lock_or_recover().is_none() {
                    let all_content =
                        crate::structure::traverse_structure_tree_all_pages(struct_tree);
                    *self.structure_content_cache.lock_or_recover() = Some(all_content);
                }

                let cached_page_owned = self
                    .structure_content_cache
                    .lock_or_recover()
                    .as_ref()
                    .and_then(|cache| cache.get(&(page_index as u32)))
                    .cloned();
                let cached_page = cached_page_owned.as_deref();

                let order: Vec<u32> = cached_page
                    .map(|content| content.iter().filter_map(|c| c.mcid).collect())
                    .unwrap_or_default();

                let mut role_map: std::collections::HashMap<u32, crate::pipeline::StructRole> =
                    std::collections::HashMap::new();
                let mut block_map: std::collections::HashMap<u32, u32> =
                    std::collections::HashMap::new();
                let mut preformatted_set: std::collections::HashSet<u32> =
                    std::collections::HashSet::new();
                if let Some(content) = cached_page {
                    for item in content {
                        if let Some(mcid) = item.mcid {
                            if item.preformatted {
                                preformatted_set.insert(mcid);
                            }
                            let role = if let Some(level) = item.heading_level {
                                Some(crate::pipeline::StructRole::Heading(level))
                            } else {
                                item.list_role.map(|lr| match lr {
                                    crate::structure::ListRole::LI => {
                                        crate::pipeline::StructRole::ListItem
                                    }
                                    crate::structure::ListRole::Lbl => {
                                        crate::pipeline::StructRole::ListItemLabel
                                    }
                                    crate::structure::ListRole::LBody => {
                                        crate::pipeline::StructRole::ListItemBody
                                    }
                                })
                            };
                            if let Some(r) = role {
                                use std::collections::hash_map::Entry;
                                match role_map.entry(mcid) {
                                    Entry::Vacant(e) => {
                                        e.insert(r);
                                    }
                                    Entry::Occupied(mut e) => {
                                        let existing = *e.get();
                                        let new_is_heading =
                                            matches!(r, crate::pipeline::StructRole::Heading(_));
                                        let existing_is_heading = matches!(
                                            existing,
                                            crate::pipeline::StructRole::Heading(_)
                                        );
                                        if new_is_heading && !existing_is_heading {
                                            e.insert(r);
                                        }
                                    }
                                }
                            }
                            block_map.entry(mcid).or_insert(item.block_id);
                        }
                    }
                }

                let role_map_opt = if role_map.is_empty() {
                    None
                } else {
                    Some(role_map)
                };
                let block_map_opt = if block_map.is_empty() {
                    None
                } else {
                    Some(block_map)
                };
                let preformatted_opt = if preformatted_set.is_empty() {
                    None
                } else {
                    Some(preformatted_set)
                };

                if !order.is_empty() {
                    log::debug!(
                        "Extracted {} MCIDs ({} typed, {} blocked) from structure tree for page {}",
                        order.len(),
                        role_map_opt.as_ref().map(|m| m.len()).unwrap_or(0),
                        block_map_opt.as_ref().map(|m| m.len()).unwrap_or(0),
                        page_index
                    );
                    (Some(order), role_map_opt, block_map_opt, preformatted_opt)
                } else {
                    log::debug!(
                        "No MCIDs found for page {}, reading order strategy will use geometric fallback",
                        page_index
                    );
                    (None, role_map_opt, block_map_opt, preformatted_opt)
                }
            } else {
                log::debug!(
                    "No structure tree found, reading order strategy will use geometric fallback"
                );
                (None, None, None, None)
            }
        };

        let pipeline = TextPipeline::with_config(pipeline_config.clone());

        let mut context = ReadingOrderContext::new()
            .with_page(page_index as u32)
            .with_preserve_input_order(prose_reordered || sidebar_reordered);
        if let Some(order) = mcid_order {
            context = context.with_mcid_order(order);
        }

        let spans = match Self::merge_interleaved_rtl_lines(&spans) {
            Some(merged) => merged,
            None => spans,
        };
        let mut ordered_spans = pipeline.process(spans, context)?;

        if mcid_to_role.is_some() || mcid_to_block_id.is_some() || mcid_preformatted.is_some() {
            for s in ordered_spans.iter_mut() {
                if let Some(mcid) = s.span.mcid {
                    if let Some(role) = mcid_to_role.as_ref().and_then(|m| m.get(&mcid)) {
                        s.struct_role = Some(*role);
                    }
                    if let Some(bid) = mcid_to_block_id.as_ref().and_then(|m| m.get(&mcid)) {
                        s.block_id = Some(*bid);
                    }
                    if mcid_preformatted
                        .as_ref()
                        .is_some_and(|m| m.contains(&mcid))
                    {
                        s.preformatted = true;
                    }
                }
            }
        }

        self.apply_actualtext_to_ordered_spans(page_index, &mut ordered_spans);

        self.apply_link_annotations_to_ordered_spans(page_index, &mut ordered_spans);

        Self::apply_rtl_logical_order_to_ordered_spans(&mut ordered_spans);

        let converter = MarkdownOutputConverter::new();
        let markdown = converter.convert_with_tables(&ordered_spans, &tables, &pipeline_config)?;

        Ok(markdown)
    }
}
