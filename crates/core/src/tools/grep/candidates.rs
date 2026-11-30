use std::sync::Arc;

use crate::path::ResolvedPath;

#[derive(Clone, Debug)]
pub struct Candidate {
    pub path: Arc<ResolvedPath>,
}

use super::request::{GrepError, GrepMemoryPolicy};

use crate::runtime::MemoryReservation;

pub struct CandidateCollection {
    candidates: Vec<Candidate>,
    memory_limit: usize,
    reservation_base_bytes: usize,
    memory: Option<MemoryReservation>,
    pub estimated_retained_bytes: usize,
}

impl CandidateCollection {
    pub fn new(memory_policy: GrepMemoryPolicy, memory: Option<MemoryReservation>) -> Self {
        Self {
            candidates: Vec::new(),
            memory_limit: memory_policy.candidate_limit_bytes(),
            reservation_base_bytes: memory_policy.base_reservation_bytes(),
            memory,
            estimated_retained_bytes: 0,
        }
    }

    pub fn admit(&mut self, candidate: Candidate) -> Result<(), GrepError> {
        let components = candidate.path.memory_components();
        let capacity = self.candidates.capacity();
        let next_capacity = if self.candidates.len() == capacity {
            capacity.saturating_mul(2).max(16)
        } else {
            capacity
        };
        let retained = self
            .estimated_retained_bytes
            .saturating_add(
                (next_capacity - capacity).saturating_mul(std::mem::size_of::<Candidate>()),
            )
            .saturating_add(components.key_capacity)
            .saturating_add(components.capability_key_capacity)
            .saturating_add(components.absolute_capacity)
            .saturating_add(components.sort_key_capacity)
            .saturating_add(components.slash_path_capacity)
            .saturating_add(std::mem::size_of::<ResolvedPath>());
        if retained > self.memory_limit {
            return Err(GrepError::CandidateMemory);
        }
        if self.memory.as_mut().is_some_and(|memory| {
            !memory.try_grow_to(self.reservation_base_bytes.saturating_add(retained))
        }) {
            return Err(GrepError::MemoryBusy);
        }
        self.candidates
            .try_reserve_exact(next_capacity - self.candidates.len())
            .map_err(|_| GrepError::CandidateMemory)?;
        self.estimated_retained_bytes = retained;
        self.candidates.push(candidate);
        Ok(())
    }

    pub fn in_display_order(&mut self) -> &[Candidate] {
        self.candidates.sort_unstable_by(|left, right| {
            crate::path::display_path(left.path.absolute())
                .cmp(&crate::path::display_path(right.path.absolute()))
                .then_with(|| left.path.sort_key().cmp(right.path.sort_key()))
        });
        &self.candidates
    }
}

pub fn candidate(path: ResolvedPath) -> Result<Candidate, super::request::GrepError> {
    path.absolute().to_str().ok_or_else(|| {
        super::request::GrepError::Validation("candidate path is not valid Unicode".to_owned())
    })?;
    Ok(Candidate {
        path: Arc::new(path),
    })
}
