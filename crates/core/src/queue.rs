use crate::model::{EnqueuePos, QueueSnapshot, QueueSource, RepeatMode, Track, TrackId};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrevAction {
    RestartTrack,
    GoToPrevious,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedQueue {
    pub original_order: Vec<Track>,
    pub active_order: Vec<Track>,
    pub current_index: Option<usize>,
    pub radio_start_index: Option<usize>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub source: Option<QueueSource>,
    pub position_ms: u64,
}

/// Owns playback queue ordering, stable shuffle, repeat logic, and radio tail tracking.
/// Provides a single point of decision for advancing tracks (avoiding SimpMusic's dual-path bugs).
#[derive(Debug, Default, Clone)]
pub struct QueueManager {
    original_order: Vec<Track>,
    active_order: Vec<Track>,
    current_index: Option<usize>,
    radio_start_index: Option<usize>,
    shuffle: bool,
    repeat: RepeatMode,
    source: Option<QueueSource>,
}

impl QueueManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn play_list(
        &mut self,
        tracks: Vec<Track>,
        index: usize,
        source: QueueSource,
    ) -> Option<&Track> {
        if tracks.is_empty() {
            self.clear();
            return None;
        }
        let clamped_idx = index.min(tracks.len() - 1);
        self.original_order = tracks.clone();
        self.source = Some(source);
        self.radio_start_index = None;

        if self.shuffle {
            let current = tracks[clamped_idx].clone();
            let mut rest: Vec<Track> = tracks
                .into_iter()
                .enumerate()
                .filter_map(|(i, t)| (i != clamped_idx).then_some(t))
                .collect();
            let mut rng = rand::rng();
            rest.shuffle(&mut rng);
            let mut order = Vec::with_capacity(rest.len() + 1);
            order.push(current);
            order.extend(rest);
            self.active_order = order;
            self.current_index = Some(0);
        } else {
            self.active_order = tracks;
            self.current_index = Some(clamped_idx);
        }

        self.current()
    }

    pub fn clear(&mut self) {
        self.original_order.clear();
        self.active_order.clear();
        self.current_index = None;
        self.radio_start_index = None;
        self.source = None;
    }

    pub fn current(&self) -> Option<&Track> {
        self.current_index.and_then(|i| self.active_order.get(i))
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    pub fn source(&self) -> Option<&QueueSource> {
        self.source.as_ref()
    }

    pub fn items(&self) -> &[Track] {
        &self.active_order
    }

    /// Updates metadata for any queued track matching `updated.id` in both active and original order.
    pub fn update_track(&mut self, updated: &Track) -> bool {
        let mut changed = false;
        for t in self
            .active_order
            .iter_mut()
            .chain(self.original_order.iter_mut())
        {
            if t.id == updated.id {
                *t = updated.clone();
                changed = true;
            }
        }
        changed
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn jump_to(&mut self, index: usize) -> Option<&Track> {
        if index < self.active_order.len() {
            self.current_index = Some(index);
            self.current()
        } else {
            None
        }
    }

    /// Single decision point for advancing to the next track.
    /// `natural_eof`: true when triggered by EOF; false when user clicks Next.
    pub fn advance(&mut self, natural_eof: bool) -> Option<&Track> {
        let cur = self.current_index?;
        if self.active_order.is_empty() {
            return None;
        }

        if natural_eof && self.repeat == RepeatMode::One {
            return self.current();
        }

        if cur + 1 < self.active_order.len() {
            self.current_index = Some(cur + 1);
            return self.current();
        }

        if self.repeat == RepeatMode::All {
            self.current_index = Some(0);
            return self.current();
        }

        None
    }

    /// Look ahead without mutating queue state (used for 20s-before-end URL prefetch).
    pub fn peek_next(&self) -> Option<&Track> {
        let cur = self.current_index?;
        if self.active_order.is_empty() {
            return None;
        }
        if self.repeat == RepeatMode::One {
            return self.active_order.get(cur);
        }
        if cur + 1 < self.active_order.len() {
            self.active_order.get(cur + 1)
        } else if self.repeat == RepeatMode::All {
            self.active_order.first()
        } else {
            None
        }
    }

    /// Previous track rule from Phase 2:
    /// if current position <= 3s and there is a previous track (or Repeat::All), go to previous;
    /// otherwise restart current track at 0.
    pub fn previous(&mut self, current_pos_ms: u64) -> (PrevAction, Option<&Track>) {
        if current_pos_ms > 3_000 {
            return (PrevAction::RestartTrack, self.current());
        }
        let Some(cur) = self.current_index else {
            return (PrevAction::RestartTrack, None);
        };
        if cur > 0 {
            self.current_index = Some(cur - 1);
            (PrevAction::GoToPrevious, self.current())
        } else if self.repeat == RepeatMode::All && !self.active_order.is_empty() {
            self.current_index = Some(self.active_order.len() - 1);
            (PrevAction::GoToPrevious, self.current())
        } else {
            (PrevAction::RestartTrack, self.current())
        }
    }

    /// Stable shuffle toggle: preserves `original_order` and restores it when turned off,
    /// keeping the currently playing track active.
    pub fn toggle_shuffle(&mut self) -> bool {
        self.shuffle = !self.shuffle;
        let current_id = self.current().map(|t| t.id.clone());

        if self.shuffle {
            if let Some(cur_id) = current_id {
                let mut rest: Vec<Track> = self.original_order.clone();
                let mut cur_track = None;
                if let Some(pos) = rest.iter().position(|t| t.id == cur_id) {
                    cur_track = Some(rest.remove(pos));
                }
                let mut rng = rand::rng();
                rest.shuffle(&mut rng);
                let mut order = Vec::with_capacity(rest.len() + 1);
                if let Some(ct) = cur_track {
                    order.push(ct);
                }
                order.extend(rest);
                self.active_order = order;
                self.current_index = if self.active_order.is_empty() {
                    None
                } else {
                    Some(0)
                };
            }
        } else {
            self.active_order = self.original_order.clone();
            if let Some(cur_id) = current_id {
                self.current_index = self.active_order.iter().position(|t| t.id == cur_id);
            }
        }

        self.shuffle
    }

    pub fn cycle_repeat(&mut self) -> RepeatMode {
        self.repeat = self.repeat.cycle();
        self.repeat
    }

    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    pub fn enqueue(&mut self, tracks: Vec<Track>, pos: EnqueuePos) {
        if tracks.is_empty() {
            return;
        }
        if self.active_order.is_empty() {
            self.original_order = tracks.clone();
            self.active_order = tracks;
            self.current_index = Some(0);
            return;
        }
        match pos {
            EnqueuePos::Next => {
                let insert_at = self
                    .current_index
                    .map_or(0, |i| i + 1)
                    .min(self.active_order.len());
                for (offset, track) in tracks.iter().cloned().enumerate() {
                    self.active_order.insert(insert_at + offset, track);
                }
                if let Some(r_start) = self.radio_start_index.as_mut()
                    && insert_at <= *r_start
                {
                    *r_start += tracks.len();
                }
                self.original_order.extend(tracks);
            }
            EnqueuePos::End => {
                self.active_order.extend(tracks.iter().cloned());
                self.original_order.extend(tracks);
            }
        }
    }

    /// Appends radio continuation tracks, deduplicating by videoId.
    pub fn append_radio_tracks(&mut self, tracks: Vec<Track>) -> usize {
        let existing: std::collections::HashSet<TrackId> =
            self.active_order.iter().map(|t| t.id.clone()).collect();
        let fresh: Vec<Track> = tracks
            .into_iter()
            .filter(|t| !existing.contains(&t.id))
            .collect();
        if fresh.is_empty() {
            return 0;
        }
        if self.radio_start_index.is_none() {
            self.radio_start_index = Some(self.active_order.len());
        }
        let added = fresh.len();
        self.active_order.extend(fresh.iter().cloned());
        self.original_order.extend(fresh);
        added
    }

    /// Returns true when active queue is a radio and fewer than 5 tracks remain after the current one.
    pub fn needs_radio_continuation(&self) -> bool {
        if !matches!(self.source, Some(QueueSource::Radio(_))) {
            return false;
        }
        let Some(cur) = self.current_index else {
            return false;
        };
        let remaining = self.active_order.len().saturating_sub(cur + 1);
        remaining < 5
    }

    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        let len = self.active_order.len();
        if from >= len || to >= len || from == to {
            return false;
        }
        let item = self.active_order.remove(from);
        self.active_order.insert(to, item);

        if let Some(cur) = self.current_index {
            self.current_index = Some(if cur == from {
                to
            } else if from < cur && to >= cur {
                cur - 1
            } else if from > cur && to <= cur {
                cur + 1
            } else {
                cur
            });
        }

        if !self.shuffle {
            self.original_order = self.active_order.clone();
        }
        true
    }

    pub fn remove_item(&mut self, index: usize) -> bool {
        if index >= self.active_order.len() {
            return false;
        }
        let removed = self.active_order.remove(index);
        if let Some(pos) = self.original_order.iter().position(|t| t.id == removed.id) {
            self.original_order.remove(pos);
        }

        if let Some(r_start) = self.radio_start_index.as_mut() {
            if index < *r_start {
                *r_start = r_start.saturating_sub(1);
            }
            if *r_start >= self.active_order.len() {
                self.radio_start_index = None;
            }
        }

        if let Some(cur) = self.current_index {
            if self.active_order.is_empty() {
                self.current_index = None;
            } else if index < cur {
                self.current_index = Some(cur - 1);
            } else if index == cur {
                self.current_index = Some(cur.min(self.active_order.len() - 1));
            }
        }
        true
    }

    pub fn snapshot(&self) -> QueueSnapshot {
        QueueSnapshot {
            current_index: self.current_index,
            items: self.active_order.clone(),
            radio_start_index: self.radio_start_index,
            shuffle: self.shuffle,
            repeat: self.repeat,
            source: self.source.clone(),
        }
    }

    pub fn to_persisted(&self, position_ms: u64) -> PersistedQueue {
        PersistedQueue {
            original_order: self.original_order.clone(),
            active_order: self.active_order.clone(),
            current_index: self.current_index,
            radio_start_index: self.radio_start_index,
            shuffle: self.shuffle,
            repeat: self.repeat,
            source: self.source.clone(),
            position_ms,
        }
    }

    pub fn restore(&mut self, persisted: PersistedQueue) {
        self.original_order = persisted.original_order;
        self.active_order = persisted.active_order;
        self.current_index = persisted
            .current_index
            .filter(|&i| i < self.active_order.len());
        self.radio_start_index = persisted
            .radio_start_index
            .filter(|&i| i < self.active_order.len());
        self.shuffle = persisted.shuffle;
        self.repeat = persisted.repeat;
        self.source = persisted.source;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ArtistRef, TrackKind};

    fn make_track(id: &str) -> Track {
        Track {
            id: TrackId::new(id),
            title: format!("Track {id}"),
            artists: vec![ArtistRef {
                id: None,
                name: String::from("Artist"),
            }],
            album: None,
            duration_s: 180,
            thumb: String::new(),
            explicit: false,
            kind: TrackKind::Song,
        }
    }

    #[test]
    fn test_stable_shuffle_restores_original_order() {
        let mut q = QueueManager::new();
        let tracks: Vec<Track> = (0..10).map(|i| make_track(&format!("t{i}"))).collect();
        q.play_list(tracks.clone(), 3, QueueSource::Liked);
        assert_eq!(q.current().unwrap().id.as_str(), "t3");

        assert!(q.toggle_shuffle());
        // Current track stays at index 0 when shuffled
        assert_eq!(q.current().unwrap().id.as_str(), "t3");
        assert_eq!(q.items().len(), 10);

        assert!(!q.toggle_shuffle());
        // Exact original order restored, current track still t3 at index 3
        let ids: Vec<&str> = q.items().iter().map(|t| t.id.as_str()).collect();
        let expected: Vec<String> = (0..10).map(|i| format!("t{i}")).collect();
        assert_eq!(ids, expected.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        assert_eq!(q.current_index(), Some(3));
        assert_eq!(q.current().unwrap().id.as_str(), "t3");
    }

    #[test]
    fn test_repeat_modes_eof_vs_manual() {
        let mut q = QueueManager::new();
        let tracks = vec![make_track("a"), make_track("b")];
        q.play_list(tracks, 0, QueueSource::Liked);

        // Repeat::One repeats on natural EOF, advances on manual Next
        q.set_repeat(RepeatMode::One);
        assert_eq!(q.advance(true).unwrap().id.as_str(), "a");
        assert_eq!(q.advance(false).unwrap().id.as_str(), "b");

        // Repeat::Off stops at end
        q.set_repeat(RepeatMode::Off);
        assert!(q.advance(true).is_none());

        // Repeat::All wraps around
        q.set_repeat(RepeatMode::All);
        assert_eq!(q.advance(true).unwrap().id.as_str(), "a");
    }

    #[test]
    fn test_previous_three_second_rule() {
        let mut q = QueueManager::new();
        q.play_list(
            vec![make_track("a"), make_track("b")],
            1,
            QueueSource::Liked,
        );

        let (act, tr) = q.previous(5_000);
        assert_eq!(act, PrevAction::RestartTrack);
        assert_eq!(tr.unwrap().id.as_str(), "b");

        let (act, tr) = q.previous(2_500);
        assert_eq!(act, PrevAction::GoToPrevious);
        assert_eq!(tr.unwrap().id.as_str(), "a");
    }

    #[test]
    fn test_move_and_remove_update_current_index() {
        let mut q = QueueManager::new();
        q.play_list(
            vec![
                make_track("a"),
                make_track("b"),
                make_track("c"),
                make_track("d"),
            ],
            1,
            QueueSource::Liked,
        );
        assert!(q.move_item(0, 2)); // [b, c, a, d], current "b" moved from 1 -> 0
        assert_eq!(q.current_index(), Some(0));
        assert_eq!(q.current().unwrap().id.as_str(), "b");

        assert!(q.remove_item(1)); // [b, a, d]
        assert_eq!(q.current_index(), Some(0));
        assert_eq!(q.items().len(), 3);
    }

    #[test]
    fn test_radio_continuation_threshold() {
        let mut q = QueueManager::new();
        let tracks: Vec<Track> = (0..6).map(|i| make_track(&format!("r{i}"))).collect();
        q.play_list(tracks, 0, QueueSource::Radio(TrackId::new("r0")));
        assert!(!q.needs_radio_continuation()); // 5 remaining

        q.advance(false);
        assert!(q.needs_radio_continuation()); // 4 remaining (< 5)
    }
}
