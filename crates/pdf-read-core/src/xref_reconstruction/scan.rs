use super::*;

const SCAN_CHUNK_BYTES: usize = 512 * 1024;

const SCAN_OVERLAP_BYTES: usize = 64;

const TRAILER_WINDOW_BYTES: usize = 64 * 1024;

pub(crate) struct ScanChunk {
    pub(crate) bytes: Vec<u8>,
    base: usize,

    fresh_from: usize,
}

impl ScanChunk {
    pub(crate) fn absolute(&self, start: usize) -> Option<usize> {
        (start >= self.fresh_from).then_some(self.base + start)
    }
}

pub(crate) struct ScanChunks<'reader, R: Read + Seek> {
    reader: &'reader mut R,
    buffer: Vec<u8>,
    overlap: usize,
    base: usize,
    carried: usize,
    finished: bool,
}

impl<'reader, R: Read + Seek> ScanChunks<'reader, R> {
    pub(crate) fn new(reader: &'reader mut R) -> Result<Self> {
        Self::with_overlap(reader, SCAN_OVERLAP_BYTES)
    }

    pub(crate) fn with_overlap(reader: &'reader mut R, overlap: usize) -> Result<Self> {
        crate::budget::check_xref_rebuild(SCAN_CHUNK_BYTES + overlap)?;
        reader.seek(SeekFrom::Start(0))?;
        Ok(Self {
            reader,
            buffer: Vec::with_capacity(SCAN_CHUNK_BYTES + overlap),
            overlap,
            base: 0,
            carried: 0,
            finished: false,
        })
    }
}

impl<R: Read + Seek> Iterator for ScanChunks<'_, R> {
    type Item = Result<ScanChunk>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        if let Err(error) = crate::budget::check_cancelled() {
            self.finished = true;
            return Some(Err(error));
        }

        let carried = self.carried;
        if carried > 0 {
            let tail_start = self.buffer.len() - carried;
            self.buffer.copy_within(tail_start.., 0);
        }
        self.buffer.truncate(carried);

        let mut filled = carried;
        let mut scratch = [0_u8; 64 * 1024];
        while filled < SCAN_CHUNK_BYTES {
            let want = scratch.len().min(SCAN_CHUNK_BYTES - filled);
            match self.reader.read(&mut scratch[..want]) {
                Ok(0) => {
                    self.finished = true;
                    break;
                }
                Ok(read) => {
                    self.buffer.extend_from_slice(&scratch[..read]);
                    filled += read;
                }
                Err(error) => {
                    self.finished = true;
                    return Some(Err(Error::Io(error)));
                }
            }
        }
        if self.buffer.len() <= carried && self.finished {
            return None;
        }

        let chunk = ScanChunk {
            bytes: self.buffer.clone(),
            base: self.base.saturating_sub(carried),
            fresh_from: carried,
        };
        self.base = chunk.base + self.buffer.len();
        self.carried = if self.finished {
            0
        } else {
            self.overlap.min(self.buffer.len())
        };
        Some(Ok(chunk))
    }
}

fn read_window<R: Read + Seek>(reader: &mut R, offset: usize, bytes: usize) -> Result<Vec<u8>> {
    crate::budget::check_xref_rebuild(bytes)?;
    reader.seek(SeekFrom::Start(offset as u64))?;
    let mut window = Vec::new();
    reader.take(bytes as u64).read_to_end(&mut window)?;
    Ok(window)
}

pub(super) fn find_trailer<R: Read + Seek>(
    trailer_offsets: &[usize],
    reader: &mut R,
    xref: &CrossRefTable,
) -> Result<(Object, Vec<(ObjectRef, Object)>)> {
    log::debug!("Searching for trailer dictionary...");

    let mut best_trailer: Option<(Object, usize)> = None;
    let mut salvaged: HashMap<String, (Object, usize)> = HashMap::new();
    for trailer_start in trailer_offsets.iter().copied() {
        log::debug!("Found trailer keyword at offset {}", trailer_start);

        let trailer_keyword_end = trailer_start + 7;
        let window = read_window(reader, trailer_keyword_end, TRAILER_WINDOW_BYTES)?;
        let input = window.as_slice();
        match parse_object(input) {
            Ok((_, obj)) => {
                if obj.as_dict().is_some_and(|d| d.get("Root").is_some()) {
                    best_trailer = Some((obj, trailer_start));
                } else {
                    if let Some(d) = obj.as_dict() {
                        for key in ["Encrypt", "ID", "Info"] {
                            if let Some(v) = d.get(key) {
                                salvaged.insert(key.to_string(), (v.clone(), trailer_start));
                            }
                        }
                    }
                    log::debug!(
                        "Parsed trailer at offset {} has no /Root — skipping (Catalog located by object scan; /Encrypt /ID /Info preserved)",
                        trailer_start
                    );
                }
            }
            Err(e) => {
                log::warn!(
                    "Failed to parse trailer dictionary at offset {}: {}",
                    trailer_start,
                    e
                );
            }
        }
    }
    if let Some((mut trailer, best_off)) = best_trailer {
        if !salvaged.is_empty() {
            if let Object::Dictionary(d) = &mut trailer {
                for (key, (value, off)) in &salvaged {
                    match d.get(key) {
                        Some(_) if *off <= best_off => {}
                        _ => {
                            d.insert(key.clone(), value.clone());
                        }
                    }
                }
            }
        }
        log::info!("Successfully parsed trailer dictionary (last /Root-bearing occurrence)");
        return Ok((trailer, Vec::new()));
    }

    log::info!(
        "No /Root-bearing trailer found; reconstructing minimal trailer via Catalog scan..."
    );
    let salvaged_values: HashMap<String, Object> =
        salvaged.into_iter().map(|(k, (v, _))| (k, v)).collect();
    reconstruct_minimal_trailer(reader, xref, &salvaged_values)
}
