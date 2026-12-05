//! Now Playing lyrics scrolling/fetching, music page hit/click handling, and volume control.

use crate::*;

impl State {
    /// Index of the lyric line being sung (or evenly estimated from `play_pos / duration` for plain lyrics), -1 before the first synced line.
    pub(crate) fn lyric_target(&self) -> f64 {
        match &self.lyrics {
            lyrics::Status::Synced(lines) => {
                let at = self.play_pos + 0.25;
                lines.partition_point(|l| l.time <= at) as f64 - 1.
            }
            lyrics::Status::Plain(lines) => {
                if lines.len() <= 1 || self.media.duration <= 0 {
                    0.
                } else {
                    (self.play_pos / self.media.duration as f64).clamp(0., 1.)
                        * (lines.len() - 1) as f64
                }
            }
            _ => -1.,
        }
    }
    /// Floating "Follow" pill bounds centered at the bottom of the lyrics viewport.
    pub(crate) fn lyric_follow_rect(&self) -> (f64, f64, f64, f64) {
        let bottom = self.panel_h - LYRIC_BOTTOM_PAD;
        let x = (NP_W - LYRIC_FOLLOW_W) * 0.5;
        let y = (bottom - LYRIC_FOLLOW_H - LYRIC_FOLLOW_PAD).max(LYRIC_TOP);
        (x, y, LYRIC_FOLLOW_W, LYRIC_FOLLOW_H)
    }
    /// Returns the expanded lyrics viewport smoothly to live-following the active sung line.
    pub(crate) fn reset_lyric_manual(&mut self) {
        self.lyric_manual_until = None;
    }
    /// Snaps both collapsed and expanded lyric scroll positions (e.g. on track change or clear).
    pub(crate) fn snap_lyric_scroll(&mut self, pos: f64) {
        self.lyric_scroll = pos;
        self.lyric_vel = 0.;
        self.lyric_view_scroll = pos;
        self.lyric_view_vel = 0.;
        self.lyric_manual_until = None;
        self.lyric_manual_target = pos.max(0.);
    }
    /// Scrolls the expanded lyrics viewport manually and arms/refreshes the 6 s auto-follow timer.
    pub(crate) fn scroll_lyrics_by(&mut self, wheel_delta: f64, now: std::time::Instant) -> bool {
        let n = match &self.lyrics {
            lyrics::Status::Synced(lines) if lines.len() > 1 => lines.len(),
            lyrics::Status::Plain(lines) if lines.len() > 1 => lines.len(),
            _ => return false,
        };
        if !wheel_delta.is_finite() || wheel_delta == 0. {
            return false;
        }
        let max_idx = (n - 1) as f64;
        let base = if self.lyric_manual_until.is_some() {
            self.lyric_manual_target
        } else {
            self.lyric_view_scroll.max(0.)
        };
        let step = -(wheel_delta / 120.) * LYRIC_SCROLL_STEP;
        self.lyric_manual_target = (base + step).clamp(0., max_idx);
        self.lyric_manual_until = Some(now + LYRIC_MANUAL_TIMEOUT);
        true
    }
    /// Asks LRCLIB again for the current track, skipping the disk cache.
    pub(crate) fn retry_lyrics(&mut self) {
        self.lyrics_key.clear();
        self.fetch_lyrics(true);
    }
    /// Asks LRCLIB for the current track's lyrics once per track.
    pub(crate) fn request_lyrics(&mut self) {
        self.fetch_lyrics(false);
    }
    pub(crate) fn fetch_lyrics(&mut self, fresh: bool) {
        let playing_something = !(self.media.title == media::IDLE_TITLE
            && self.media.artist == media::IDLE_ARTIST)
            && !self.media.title.is_empty();
        if playing_something && !self.media.lyrics_allowed {
            if !self.lyrics_key.is_empty() || !matches!(self.lyrics, lyrics::Status::Unsupported) {
                self.lyrics_key.clear();
                self.snap_lyric_scroll(-1.);
                self.lyric_heights.borrow_mut().clear();
                self.lyric_tops.borrow_mut().clear();
                self.lyric_hits.borrow_mut().clear();
                self.lyrics = lyrics::Status::Unsupported;
            }
            return;
        }
        if !playing_something {
            if !self.lyrics_key.is_empty() || !matches!(self.lyrics, lyrics::Status::NotFound) {
                self.lyrics_key.clear();
                self.snap_lyric_scroll(-1.);
                self.lyric_heights.borrow_mut().clear();
                self.lyric_tops.borrow_mut().clear();
                self.lyric_hits.borrow_mut().clear();
                self.lyrics = lyrics::Status::NotFound;
            }
            return;
        }
        let key = format!("{}\0{}", self.media.title, self.media.artist);
        if key == self.lyrics_key {
            return;
        }
        self.lyrics_key = key;
        self.snap_lyric_scroll(-1.);
        self.lyric_heights.borrow_mut().clear();
        self.lyric_tops.borrow_mut().clear();
        self.lyric_hits.borrow_mut().clear();
        self.lyrics = lyrics::Status::NotFound;
        if let Some(tx) = &self.lyrics_tx {
            let request = lyrics::Request {
                key: self.lyrics_key.clone(),
                title: self.media.title.clone(),
                artist: self.media.artist.clone(),
                album: self.media.album.clone(),
                duration: self.media.duration,
                fresh,
            };
            if tx.send(request).is_ok() {
                self.lyrics = lyrics::Status::Loading;
            }
        }
    }
    /// The lyrics column shows a "no lyrics" or "couldn't reach" message that can be retried.
    pub(crate) fn lyrics_retryable(&self) -> bool {
        !self.lyrics_key.is_empty()
            && matches!(
                self.lyrics,
                lyrics::Status::NotFound | lyrics::Status::Failed
            )
    }
    /// Now Playing targets: 0..=2 transport, 4 retry lyrics, 5 lyrics, 6 mute, 7 volume slider, 8 scrubber, 9 follow lyrics, 9000+i lyric line.
    pub(crate) fn music_hit(&self, x: f64, y: f64) -> i32 {
        let cy = self.panel_h - 26.;
        for (i, &cx) in TRANSPORT_X.iter().enumerate() {
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy <= 20. * 20. {
                return i as i32;
            }
        }
        let (dx, dy) = (x - LYRICS_BTN_X, y - cy);
        if dx * dx + dy * dy <= 17. * 17. {
            return 5;
        }
        if self.vol_level >= 0. {
            if (x - SPEAKER_X).abs() <= 13. && (y - cy).abs() <= 13. {
                return 6;
            }
            if (VOL_X0 - 6. ..VOL_X1 + 6.).contains(&x) && (y - cy).abs() <= 11. {
                return 7;
            }
        }
        if (self.panel_h - 76. ..self.panel_h - 54.).contains(&y) && (MEDIA_X..MEDIA_R).contains(&x)
        {
            return 8;
        }
        if self.lyrics_t == 1.
            && self.lyrics_retryable()
            && (MEDIA_X..MEDIA_R).contains(&x)
            && (LYRIC_TOP..self.panel_h - LYRIC_BOTTOM_PAD).contains(&y)
        {
            return 4;
        }
        if self.lyrics_t == 1. && self.lyric_follow_t > 0.2 {
            let (fx, fy, fw, fh) = self.lyric_follow_rect();
            if (fx..fx + fw).contains(&x) && (fy..fy + fh).contains(&y) {
                return 9;
            }
        }
        if self.lyrics_t == 1. && (MEDIA_X - 4. ..MEDIA_R).contains(&x) {
            for &(y0, y1, i) in self.lyric_hits.borrow().iter() {
                if (y0..y1).contains(&y) {
                    return 9000 + i as i32;
                }
            }
        }
        -1
    }
    pub(crate) fn set_volume_x(&mut self, x: f64) {
        if self.vol_level < 0. {
            return;
        }
        let level = ((x - VOL_X0) / (VOL_X1 - VOL_X0)).clamp(0., 1.) as f32;
        self.volume.set_level(level);
        self.vol_level = level;
        if level > 0. {
            self.vol_muted = false;
        }
    }
    pub(crate) fn music_click(&mut self, x: f64, hit: i32) {
        match hit {
            0 => media::prev(),
            1 => media::play_pause(),
            2 => media::next(),
            4 => self.retry_lyrics(),
            5 => {
                self.lyrics_on = !self.lyrics_on;
                self.island_center_override = island::IslandCenterOverride::Auto;
                if !self.lyrics_on {
                    self.reset_lyric_manual();
                }
                // Turning lyrics on after a failed lookup asks LRCLIB again.
                if self.lyrics_on && matches!(self.lyrics, lyrics::Status::Failed) {
                    self.retry_lyrics();
                }
            }
            6 => {
                if self.vol_level >= 0. {
                    self.vol_muted = !self.vol_muted;
                    self.volume.set_muted(self.vol_muted);
                }
            }
            8 if self.media.duration > 0 => {
                let t = ((x - MEDIA_X) / (MEDIA_R - MEDIA_X)).clamp(0., 1.)
                    * self.media.duration as f64;
                media::seek(t as i64);
                self.play_pos = t.floor();
                self.reset_lyric_manual();
            }
            9 => self.reset_lyric_manual(),
            9000..=99999 => {
                if let lyrics::Status::Synced(lines) = &self.lyrics {
                    if let Some(line) = lines.get((hit - 9000) as usize) {
                        let t = line.time.ceil();
                        media::seek(t as i64);
                        self.play_pos = t;
                        self.reset_lyric_manual();
                    }
                }
            }
            _ => {}
        }
    }
}
