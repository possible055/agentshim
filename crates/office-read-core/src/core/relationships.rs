use std::collections::HashMap;

use quick_xml::events::Event;

use super::error::{Error, Result};
use super::opc::PartName;
use super::xml;

pub mod rel_types {

    pub const OFFICE_DOCUMENT: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

    pub const STYLES: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";

    pub const DRAWING: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing";

    pub const NUMBERING: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering";

    pub const NOTES_SLIDE: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide";
}

const STRICT_REL_PREFIX: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships/";

const TRANSITIONAL_REL_PREFIX: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";

fn normalize_rel_type(rel_type: String) -> String {
    if let Some(suffix) = rel_type.strip_prefix(STRICT_REL_PREFIX) {
        format!("{TRANSITIONAL_REL_PREFIX}{suffix}")
    } else {
        rel_type
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetMode {
    Internal,

    External,
}

#[derive(Debug, Clone)]
pub struct Relationship {
    pub id: String,

    pub rel_type: String,

    pub target: String,

    pub target_mode: TargetMode,
}

#[derive(Debug, Clone)]
pub struct Relationships {
    rels: Vec<Relationship>,
    by_id: HashMap<String, usize>,
    by_type: HashMap<String, Vec<usize>>,
}

impl Relationships {
    pub fn parse(xml_data: &[u8]) -> Result<Self> {
        let mut reader = xml::make_fast_reader(xml_data);
        let mut rels = Vec::new();

        loop {
            crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
            match reader.read_event()? {
                Event::Start(ref e) | Event::Empty(ref e)
                    if e.local_name().as_ref() == b"Relationship" =>
                {
                    let id = xml::required_attr_str(e, b"Id")?.into_owned();
                    let rel_type =
                        normalize_rel_type(xml::required_attr_str(e, b"Type")?.into_owned());
                    let target = xml::required_attr_str(e, b"Target")?.into_owned();
                    let target_mode = match xml::optional_attr_str(e, b"TargetMode")? {
                        Some(ref mode) if mode.eq_ignore_ascii_case("External") => {
                            TargetMode::External
                        }
                        Some(ref mode) if mode.eq_ignore_ascii_case("Internal") => {
                            TargetMode::Internal
                        }
                        Some(_) => {
                            return Err(Error::MalformedXml(
                                "invalid relationship TargetMode".to_owned(),
                            ));
                        }
                        None => TargetMode::Internal,
                    };
                    crate::budget::charge_opc_item("office_relationships")
                        .map_err(crate::map_office_error_to_core)?;
                    crate::budget::charge_opc_text(
                        "office_relationship_text_bytes",
                        id.len()
                            .saturating_add(rel_type.len())
                            .saturating_add(target.len()),
                    )
                    .map_err(crate::map_office_error_to_core)?;
                    rels.push(Relationship {
                        id,
                        rel_type,
                        target,
                        target_mode,
                    });
                    crate::budget::check_model_items("office_relationships", rels.len())
                        .map_err(crate::map_office_error_to_core)?;
                }
                Event::Eof => break,
                _ => {}
            }
        }

        Self::from_vec(rels)
    }

    pub fn empty() -> Self {
        Self {
            rels: Vec::new(),
            by_id: HashMap::new(),
            by_type: HashMap::new(),
        }
    }

    fn from_vec(rels: Vec<Relationship>) -> Result<Self> {
        let mut by_id = HashMap::with_capacity(rels.len());
        let mut by_type: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, r) in rels.iter().enumerate() {
            crate::budget::charge_opc_text(
                "office_relationship_index_bytes",
                r.id.len().saturating_add(r.rel_type.len()),
            )
            .map_err(crate::map_office_error_to_core)?;
            if by_id.insert(r.id.clone(), i).is_some() {
                return Err(Error::MalformedXml("duplicate relationship id".to_owned()));
            }
            by_type.entry(r.rel_type.clone()).or_default().push(i);
        }
        Ok(Self {
            rels,
            by_id,
            by_type,
        })
    }

    pub fn get_by_id(&self, id: &str) -> Option<&Relationship> {
        self.by_id.get(id).map(|&i| &self.rels[i])
    }

    pub fn first_by_type(&self, rel_type: &str) -> Option<&Relationship> {
        self.by_type
            .get(rel_type)
            .and_then(|indices| indices.first().map(|&i| &self.rels[i]))
    }

    pub fn resolve_target(&self, id: &str, source: &PartName) -> Result<PartName> {
        let rel = self
            .get_by_id(id)
            .ok_or_else(|| Error::RelationshipNotFound(id.to_string()))?;

        if rel.target_mode == TargetMode::External {
            return Err(Error::Unsupported(format!(
                "cannot resolve external target: {}",
                rel.target
            )));
        }

        source.resolve_relative(&rel.target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_relationships_and_rejects_ambiguous_ids_and_modes() {
        let relationships = Relationships::parse(br#"<Relationships>
            <Relationship Id="r1" Type="http://purl.oclc.org/ooxml/officeDocument/relationships/styles" Target="styles.xml"/>
            </Relationships>"#).expect("relationships");
        assert_eq!(
            relationships
                .get_by_id("r1")
                .expect("relationship")
                .rel_type,
            rel_types::STYLES
        );
        assert_eq!(
            relationships
                .resolve_target("r1", &PartName::new("/word/document.xml").expect("source"))
                .expect("target"),
            PartName::new("/word/styles.xml").expect("expected part")
        );
        for malformed in [
            br#"<Relationships><Relationship Id="r1" Type="t" Target="x"/><Relationship Id="r1" Type="t" Target="y"/></Relationships>"#.as_slice(),
            br#"<Relationships><Relationship Id="r1" Type="t" Target="x" TargetMode="unknown"/></Relationships>"#.as_slice(),
        ] {
            assert!(matches!(Relationships::parse(malformed), Err(Error::MalformedXml(_))));
        }
    }
}
