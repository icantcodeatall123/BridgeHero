//! A port of the `midi-file` npm package's `parseMidi` (v1.2.4), including its lax behavior on
//! malformed input: reads past the end of a chunk yield `undefined` (here `None`/`NaN`) instead of
//! failing, chunk lengths are read as signed 32-bit values, and its quirks (e.g. the running status
//! check that never fires because `lastEventTypeByte` is hoisted as `undefined`) are reproduced.
//!
//! Only the event data that scan-chart reads is kept; all events still consume the same bytes and
//! throw the same errors as the original.

use crate::js::{latin1_to_string, number_to_string, to_int32};

#[derive(Debug, Clone)]
pub(crate) struct MidiHeader {
    /// `NaN` if the header chunk was truncated.
    pub format: f64,
    /// `None` if the time division is in SMPTE frames; may be `NaN` if the header chunk was truncated.
    pub ticks_per_beat: Option<f64>,
}

#[derive(Debug, Clone)]
pub(crate) enum MidiEventKind {
    Text(String),
    TrackName(String),
    Lyrics,
    /// `NaN` if the event was truncated.
    SetTempo {
        microseconds_per_beat: f64,
    },
    /// `denominator` is `1 << byte` (an int32, so it can be negative).
    TimeSignature {
        numerator: Option<u8>,
        denominator: f64,
    },
    SysEx(Vec<u8>),
    EndSysEx(Vec<u8>),
    NoteOn {
        note_number: Option<u8>,
        velocity: Option<u8>,
        channel: u8,
    },
    NoteOff {
        note_number: Option<u8>,
        velocity: Option<u8>,
        channel: u8,
    },
    Other,
}

#[derive(Debug, Clone)]
pub(crate) struct MidiEvent {
    /// Delta time when parsed; `parse_notes_from_midi` converts it to an absolute tick.
    pub delta_time: f64,
    pub kind: MidiEventKind,
}

#[derive(Debug, Clone)]
pub(crate) struct MidiData {
    pub header: MidiHeader,
    pub tracks: Vec<Vec<MidiEvent>>,
}

/// The top-level parser. Its position can become negative or `NaN` (the JS does arithmetic on
/// `undefined`), so it is tracked as an `f64` with typed-array `slice` semantics.
struct LaxParser<'a> {
    buffer: &'a [u8],
    pos: f64,
}

impl LaxParser<'_> {
    fn eof(&self) -> bool {
        self.pos >= self.buffer.len() as f64
    }

    fn read_u8(&mut self) -> Option<u8> {
        let pos = self.pos;
        self.pos += 1.0;
        if pos >= 0.0 && pos.fract() == 0.0 && pos < self.buffer.len() as f64 {
            self.buffer.get(pos as usize).copied()
        } else {
            None
        }
    }

    /// `Uint8Array.prototype.slice(start, end)` index resolution.
    fn resolve_index(&self, index: f64) -> usize {
        let len = self.buffer.len() as f64;
        let index = if index.is_nan() { 0.0 } else { index.trunc() };
        let resolved = if index < 0.0 {
            (len + index).max(0.0)
        } else {
            index.min(len)
        };
        resolved as usize
    }

    fn read_bytes(&mut self, length: f64) -> Vec<u8> {
        let start = self.resolve_index(self.pos);
        let end = self.resolve_index(self.pos + length);
        self.pos += length;
        if end > start {
            self.buffer[start..end].to_vec()
        } else {
            Vec::new()
        }
    }

    fn read_string(&mut self, length: f64) -> String {
        latin1_to_string(&self.read_bytes(length))
    }

    fn read_u16(&mut self) -> f64 {
        let b0 = self.read_u8();
        let b1 = self.read_u8();
        match b1 {
            Some(b1) => f64::from((i32::from(b0.unwrap_or(0))) << 8) + f64::from(b1),
            None => f64::NAN,
        }
    }

    fn read_u32(&mut self) -> f64 {
        let b0 = self.read_u8();
        let b1 = self.read_u8();
        let b2 = self.read_u8();
        let b3 = self.read_u8();
        let shifted =
            |b: Option<u8>, shift: u32| f64::from(i32::from(b.unwrap_or(0)).wrapping_shl(shift));
        match b3 {
            Some(b3) => shifted(b0, 24) + shifted(b1, 16) + shifted(b2, 8) + f64::from(b3),
            None => f64::NAN,
        }
    }
}

struct Chunk {
    id: String,
    data: Vec<u8>,
}

fn read_chunk(p: &mut LaxParser) -> Chunk {
    let id = p.read_string(4.0);
    let length = p.read_u32();
    let data = p.read_bytes(length);
    Chunk { id, data }
}

/// `parseMidi(data)`. Errors are the strings the JS throws.
pub(crate) fn parse_midi(data: &[u8]) -> Result<MidiData, String> {
    let mut p = LaxParser {
        buffer: data,
        pos: 0.0,
    };

    let header_chunk = read_chunk(&mut p);
    if header_chunk.id != "MThd" {
        return Err(format!(
            "Bad MIDI file.  Expected 'MHdr', got: '{}'",
            header_chunk.id
        ));
    }
    let (header, num_tracks) = parse_header(&header_chunk.data);

    let mut tracks = Vec::new();
    let mut i = 0.0;
    while !p.eof() && i < num_tracks {
        let track_chunk = read_chunk(&mut p);
        if track_chunk.id != "MTrk" {
            return Err(format!(
                "Bad MIDI file.  Expected 'MTrk', got: '{}'",
                track_chunk.id
            ));
        }
        tracks.push(parse_track(&track_chunk.data)?);
        i += 1.0;
    }

    Ok(MidiData { header, tracks })
}

fn parse_header(data: &[u8]) -> (MidiHeader, f64) {
    let mut p = LaxParser {
        buffer: data,
        pos: 0.0,
    };
    let format = p.read_u16();
    let num_tracks = p.read_u16();
    let time_division = p.read_u16();
    // `NaN & 0x8000` is 0
    let ticks_per_beat = if to_int32(time_division) & 0x8000 != 0 {
        None
    } else {
        Some(time_division)
    };
    (
        MidiHeader {
            format,
            ticks_per_beat,
        },
        num_tracks,
    )
}

/// The per-track parser. Positions only move forward here (a negative length is rejected), so reads
/// past the end are the only source of `undefined`.
struct TrackParser<'a> {
    buffer: &'a [u8],
    pos: usize,
}

impl TrackParser<'_> {
    fn eof(&self) -> bool {
        self.pos >= self.buffer.len()
    }

    fn read_u8(&mut self) -> Option<u8> {
        let value = self.buffer.get(self.pos).copied();
        self.pos = self.pos.saturating_add(1);
        value
    }

    fn read_var_int(&mut self) -> f64 {
        let mut result: f64 = 0.0;
        while !self.eof() {
            let Some(b) = self.read_u8() else { break };
            if b & 0x80 != 0 {
                result += f64::from(b & 0x7f);
                result = f64::from(to_int32(result).wrapping_shl(7));
            } else {
                return result + f64::from(b);
            }
        }
        // premature eof
        result
    }

    fn read_bytes(&mut self, length: f64) -> Result<Vec<u8>, String> {
        if length < 0.0 {
            // The JS parser moves backwards here and never terminates
            return Err("Invalid .mid file: negative event length".to_string());
        }
        let start = self.pos.min(self.buffer.len());
        let end = (self.pos as f64 + length).min(self.buffer.len() as f64) as usize;
        let bytes = if end > start {
            self.buffer[start..end].to_vec()
        } else {
            Vec::new()
        };
        self.pos = (self.pos as f64 + length).min(usize::MAX as f64) as usize;
        Ok(bytes)
    }

    fn read_string(&mut self, length: f64) -> Result<String, String> {
        Ok(latin1_to_string(&self.read_bytes(length)?))
    }

    fn read_u16_parts(&mut self) {
        self.read_u8();
        self.read_u8();
    }

    fn read_u24(&mut self) -> f64 {
        let b0 = self.read_u8();
        let b1 = self.read_u8();
        let b2 = self.read_u8();
        match b2 {
            Some(b2) => {
                f64::from(u32::from(b0.unwrap_or(0)) << 16)
                    + f64::from(u32::from(b1.unwrap_or(0)) << 8)
                    + f64::from(b2)
            }
            None => f64::NAN,
        }
    }
}

fn parse_track(data: &[u8]) -> Result<Vec<MidiEvent>, String> {
    let mut p = TrackParser {
        buffer: data,
        pos: 0,
    };
    let mut events = Vec::new();
    // `var lastEventTypeByte = null` is declared after `return events`, so it is hoisted as `undefined`
    // and the "Running status byte encountered before status byte" check never fires.
    let mut last_event_type_byte: Option<u8> = None;

    while !p.eof() {
        events.push(read_event(&mut p, &mut last_event_type_byte)?);
    }
    Ok(events)
}

fn expect_length(name: &str, expected: &str, length: f64, valid: bool) -> Result<(), String> {
    if valid {
        Ok(())
    } else {
        Err(format!(
            "Expected length for {name} event is {expected}, got {}",
            number_to_string(length)
        ))
    }
}

fn read_event(
    p: &mut TrackParser,
    last_event_type_byte: &mut Option<u8>,
) -> Result<MidiEvent, String> {
    let delta_time = p.read_var_int();
    let event_type_byte = p.read_u8();

    // `(undefined & 0xf0) === 0xf0` is false
    if let Some(type_byte) = event_type_byte
        && type_byte & 0xf0 == 0xf0
    {
        let kind = if type_byte == 0xff {
            // meta event
            let metatype_byte = p.read_u8();
            let length = p.read_var_int();
            match metatype_byte {
                Some(0x00) => {
                    expect_length("sequenceNumber", "2", length, length == 2.0)?;
                    p.read_u16_parts();
                    MidiEventKind::Other
                }
                Some(0x01) => MidiEventKind::Text(p.read_string(length)?),
                Some(0x02 | 0x04 | 0x06 | 0x07) => {
                    p.read_string(length)?;
                    MidiEventKind::Other
                }
                Some(0x03) => MidiEventKind::TrackName(p.read_string(length)?),
                Some(0x05) => {
                    p.read_string(length)?;
                    MidiEventKind::Lyrics
                }
                Some(0x20) => {
                    expect_length("channelPrefix", "1", length, length == 1.0)?;
                    p.read_u8();
                    MidiEventKind::Other
                }
                Some(0x21) => {
                    expect_length("portPrefix", "1", length, length == 1.0)?;
                    p.read_u8();
                    MidiEventKind::Other
                }
                Some(0x2f) => {
                    expect_length("endOfTrack", "0", length, length == 0.0)?;
                    MidiEventKind::Other
                }
                Some(0x51) => {
                    expect_length("setTempo", "3", length, length == 3.0)?;
                    MidiEventKind::SetTempo {
                        microseconds_per_beat: p.read_u24(),
                    }
                }
                Some(0x54) => {
                    expect_length("smpteOffset", "5", length, length == 5.0)?;
                    for _ in 0..5 {
                        p.read_u8();
                    }
                    MidiEventKind::Other
                }
                Some(0x58) => {
                    expect_length(
                        "timeSignature",
                        "4 or 2",
                        length,
                        length == 2.0 || length == 4.0,
                    )?;
                    let numerator = p.read_u8();
                    // `1 << undefined` is `1 << 0`
                    let denominator =
                        f64::from(1i32.wrapping_shl(u32::from(p.read_u8().unwrap_or(0))));
                    if length == 4.0 {
                        p.read_u8();
                        p.read_u8();
                    }
                    MidiEventKind::TimeSignature {
                        numerator,
                        denominator,
                    }
                }
                Some(0x59) => {
                    expect_length("keySignature", "2", length, length == 2.0)?;
                    p.read_u8();
                    p.read_u8();
                    MidiEventKind::Other
                }
                // sequencerSpecific (0x7f) and unknownMeta (including an `undefined` metatype byte)
                _ => {
                    p.read_bytes(length)?;
                    MidiEventKind::Other
                }
            }
        } else if type_byte == 0xf0 {
            let length = p.read_var_int();
            MidiEventKind::SysEx(p.read_bytes(length)?)
        } else if type_byte == 0xf7 {
            let length = p.read_var_int();
            MidiEventKind::EndSysEx(p.read_bytes(length)?)
        } else {
            return Err(format!("Unrecognised MIDI event type byte: {type_byte}"));
        };
        return Ok(MidiEvent { delta_time, kind });
    }

    // channel event
    let (param1, status) = match event_type_byte {
        Some(type_byte) if type_byte & 0x80 != 0 => {
            let param1 = p.read_u8();
            *last_event_type_byte = Some(type_byte);
            (param1, type_byte)
        }
        // running status - reuse lastEventTypeByte as the event type (`undefined` or a data byte here)
        _ => match *last_event_type_byte {
            Some(last) => (event_type_byte, last),
            // `undefined >> 4` is 0
            None => return Err("Unrecognised MIDI event type: 0".to_string()),
        },
    };
    let channel = status & 0x0f;
    let kind = match status >> 4 {
        0x08 => MidiEventKind::NoteOff {
            note_number: param1,
            velocity: p.read_u8(),
            channel,
        },
        0x09 => {
            let velocity = p.read_u8();
            if velocity == Some(0) {
                MidiEventKind::NoteOff {
                    note_number: param1,
                    velocity,
                    channel,
                }
            } else {
                MidiEventKind::NoteOn {
                    note_number: param1,
                    velocity,
                    channel,
                }
            }
        }
        0x0a | 0x0b | 0x0e => {
            p.read_u8();
            MidiEventKind::Other
        }
        0x0c | 0x0d => MidiEventKind::Other,
        other => return Err(format!("Unrecognised MIDI event type: {other}")),
    };
    Ok(MidiEvent { delta_time, kind })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(id: &str, data: &[u8]) -> Vec<u8> {
        let mut bytes = id.as_bytes().to_vec();
        bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
        bytes.extend_from_slice(data);
        bytes
    }

    #[test]
    fn parses_basic_events() {
        let mut midi = chunk("MThd", &[0, 1, 0, 1, 1, 0xE0]);
        midi.extend(chunk(
            "MTrk",
            &[
                0x00, 0xFF, 0x03, 0x04, b'T', b'E', b'S', b'T', // track name
                0x00, 0x90, 60, 100, // note on
                0x60, 60, 0, // running status note on with velocity 0 => note off
                0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20, // tempo
                0x00, 0xFF, 0x58, 0x04, 3, 2, 24, 8, // time signature
                0x00, 0xFF, 0x2F, 0x00,
            ],
        ));
        let parsed = parse_midi(&midi).expect("valid midi");
        assert_eq!(parsed.header.format, 1.0);
        assert_eq!(parsed.header.ticks_per_beat, Some(480.0));
        let track = &parsed.tracks[0];
        assert!(matches!(&track[0].kind, MidiEventKind::TrackName(name) if name == "TEST"));
        assert!(matches!(
            track[1].kind,
            MidiEventKind::NoteOn {
                note_number: Some(60),
                velocity: Some(100),
                channel: 0
            }
        ));
        assert!(matches!(
            track[2].kind,
            MidiEventKind::NoteOff {
                note_number: Some(60),
                velocity: Some(0),
                ..
            }
        ));
        assert_eq!(track[2].delta_time, 96.0);
        assert!(
            matches!(track[3].kind, MidiEventKind::SetTempo { microseconds_per_beat } if microseconds_per_beat == 500_000.0)
        );
        assert!(
            matches!(track[4].kind, MidiEventKind::TimeSignature { numerator: Some(3), denominator } if denominator == 4.0)
        );
    }

    #[test]
    fn reproduces_midi_file_errors() {
        assert_eq!(
            parse_midi(b"RIFF").err().as_deref(),
            Some("Bad MIDI file.  Expected 'MHdr', got: 'RIFF'")
        );
        let mut midi = chunk("MThd", &[0, 1, 0, 1, 0, 96]);
        midi.extend(chunk("MTrk", &[0x00, 0x40, 0x10]));
        assert_eq!(
            parse_midi(&midi).err().as_deref(),
            Some("Unrecognised MIDI event type: 0")
        );
        let mut midi = chunk("MThd", &[0, 1, 0, 1, 0, 96]);
        midi.extend(chunk("MTrk", &[0x00, 0xFF, 0x51, 0x02, 0, 0]));
        assert_eq!(
            parse_midi(&midi).err().as_deref(),
            Some("Expected length for setTempo event is 3, got 2")
        );
        let mut midi = chunk("MThd", &[0, 1, 0, 1, 0, 96]);
        midi.extend(chunk("MTrk", &[0x00, 0xF4]));
        assert_eq!(
            parse_midi(&midi).err().as_deref(),
            Some("Unrecognised MIDI event type byte: 244")
        );
    }

    #[test]
    fn truncated_events_yield_undefined_fields() {
        let mut midi = chunk("MThd", &[0, 1, 0, 1, 0, 96]);
        midi.extend(chunk("MTrk", &[0x00, 0x90, 60]));
        let parsed = parse_midi(&midi).expect("lax parse");
        assert!(matches!(
            parsed.tracks[0][0].kind,
            MidiEventKind::NoteOn {
                note_number: Some(60),
                velocity: None,
                ..
            }
        ));

        let truncated_header = chunk("MThd", &[0, 1, 0]);
        let parsed = parse_midi(&truncated_header).expect("lax parse");
        assert!(
            parsed.header.format == 1.0 && parsed.header.ticks_per_beat.is_some_and(f64::is_nan)
        );
        assert!(parsed.tracks.is_empty());
    }
}
