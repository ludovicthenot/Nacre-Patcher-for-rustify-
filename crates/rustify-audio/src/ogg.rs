use std::io::Cursor;

#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub sample_rate: u32,
    pub channels: u16,
    /// Interleaved f32 PCM samples in [-1, 1].
    pub samples: Vec<f32>,
}

impl DecodedAudio {
    pub fn frames(&self) -> usize {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() / self.channels as usize
        }
    }

    pub fn duration_ms(&self) -> u64 {
        if self.sample_rate == 0 {
            0
        } else {
            self.frames() as u64 * 1000 / self.sample_rate as u64
        }
    }
}

/// Spotify Ogg files can start with a small non-Vorbis `OggS` page (e.g.
/// playlist/stream metadata). Skip leading pages until the Vorbis
/// identification header page (`\x01vorbis`).
pub fn vorbis_start(data: &[u8]) -> Result<usize, String> {
    let mut offset = 0usize;
    while offset + 27 <= data.len() {
        if &data[offset..offset + 4] != b"OggS" {
            return Err(format!("invalid Ogg page at {offset}"));
        }
        let segments = data[offset + 26] as usize;
        let header_size = 27 + segments;
        if offset + header_size > data.len() {
            return Err("truncated Ogg page".into());
        }
        let payload = offset + header_size;
        if payload + 7 <= data.len()
            && data[payload] == 1
            && &data[payload + 1..payload + 7] == b"vorbis"
        {
            return Ok(offset);
        }
        let page_size: usize = header_size
            + data[offset + 27..offset + header_size]
                .iter()
                .map(|&b| b as usize)
                .sum::<usize>();
        if offset + page_size > data.len() {
            return Err("invalid Ogg page size".into());
        }
        offset += page_size;
    }
    Err("no Vorbis header found in Ogg file".into())
}

/// Bytes of a Spotify Ogg file up to the end of its loudness values.
pub(crate) const LOUDNESS_END: usize = 160;
/// How much music without a loudness value is turned down, in dB. It is what
/// most songs have.
const USUAL: f32 = -9.;

/// What brings a song to the loudness that all others have, as a factor. A
/// Spotify Ogg file starts with a page of its own, which has the change in dB
/// and the highest peak of the song.
pub(crate) fn level(head: &[u8]) -> f32 {
    let value = |at: usize| Some(f32::from_le_bytes(head.get(at..at + 4)?.try_into().ok()?));
    let own = head.starts_with(b"OggS") && head.get(28..35).is_some_and(|m| m != b"\x01vorbis");
    let known = value(144).zip(value(148)).filter(|&(db, peak)| own && (-40.0..=20.).contains(&db) && peak > 0.01 && peak < 8.);
    match known {
        // A quiet song is raised only as far as its peaks have room.
        Some((db, peak)) => 10f32.powf(db / 20.).min((1. / peak).max(1.)),
        None => 10f32.powf(USUAL / 20.),
    }
}

/// Returns the byte range of the Vorbis logical stream inside a Spotify Ogg
/// container: skips the leading metadata page and trims trailing padding or
/// partial bytes after the last complete Ogg page. The `ogg` crate treats any
/// byte after the final page as corruption, while some Spotify CDN files carry
/// a trailing zero padding byte.
pub fn ogg_stream_bounds(data: &[u8]) -> Result<(usize, usize), String> {
    let start = vorbis_start(data)?;
    let mut off = start;
    let mut end = start;
    while off + 27 <= data.len() {
        if &data[off..off + 4] != b"OggS" {
            break;
        }
        let segments = data[off + 26] as usize;
        let header_size = 27 + segments;
        if off + header_size > data.len() {
            break;
        }
        let body: usize = data[off + 27..off + header_size]
            .iter()
            .map(|&b| b as usize)
            .sum();
        let page_end = off + header_size + body;
        if page_end > data.len() {
            break;
        }
        off = page_end;
        end = page_end;
    }
    if end <= start {
        return Err("no complete Ogg pages after Vorbis header".into());
    }
    Ok((start, end))
}

/// Reads `(sample_rate, channels)` from the Vorbis identification header
/// without decoding any audio packets.
pub fn vorbis_info(data: &[u8]) -> Result<(u32, u16), String> {
    let start = vorbis_start(data)?;
    let segments = data
        .get(start + 26)
        .copied()
        .ok_or_else(|| "truncated Ogg page".to_string())? as usize;
    let header_size = 27 + segments;
    let payload = start + header_size;
    if payload + 16 > data.len() || data[payload] != 1 || &data[payload + 1..payload + 7] != b"vorbis" {
        return Err("no Vorbis identification packet".into());
    }
    let channels = data[payload + 11] as u16;
    let sample_rate = u32::from_le_bytes(
        data[payload + 12..payload + 16]
            .try_into()
            .map_err(|_| "truncated Vorbis header".to_string())?,
    );
    if channels == 0 || sample_rate == 0 {
        return Err("invalid Vorbis header (zero channels/rate)".into());
    }
    Ok((sample_rate, channels))
}

pub fn decode_ogg_vorbis(data: &[u8]) -> Result<DecodedAudio, String> {
    let (start, end) = ogg_stream_bounds(data)?;
    let mut reader = lewton::inside_ogg::OggStreamReader::new(Cursor::new(&data[start..end]))
        .map_err(|e| match e {
            lewton::VorbisError::OggError(oe) => format!("ogg header: {oe:?}"),
            lewton::VorbisError::BadHeader(he) => format!("vorbis header: {he:?}"),
            lewton::VorbisError::BadAudio(ae) => format!("vorbis audio: {ae:?}"),
        })?;
    let sample_rate = reader.ident_hdr.audio_sample_rate;
    let channels = reader.ident_hdr.audio_channels as u16;
    let mut samples = Vec::new();
    let mut packets = 0usize;
    loop {
        match reader.read_dec_packet_itl() {
            Ok(Some(packet)) => {
                samples.extend(packet.into_iter().map(|s| s as f32 / 32768.0));
                packets += 1;
            }
            Ok(None) => break,
            Err(e) => {
                let detail = match e {
                    lewton::VorbisError::OggError(oe) => format!("{oe:?}"),
                    lewton::VorbisError::BadAudio(ae) => format!("{ae:?}"),
                    lewton::VorbisError::BadHeader(he) => format!("{he:?}"),
                };
                return Err(format!(
                    "vorbis decode failed at packet {packets} ({} bytes decoded): {detail}",
                    samples.len()
                ));
            }
        }
    }
    Ok(DecodedAudio {
        sample_rate,
        channels,
        samples,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(flags: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"OggS");
        out.push(0);
        out.push(flags);
        out.extend_from_slice(&0i64.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        let mut remaining = payload.len();
        let mut lacing = Vec::new();
        while remaining >= 255 {
            lacing.push(255u8);
            remaining -= 255;
        }
        lacing.push(remaining as u8);
        out.push(lacing.len() as u8);
        out.extend_from_slice(&lacing);
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn songs_say_how_loud_they_are() {
        let head = |db: f32, peak: f32| {
            let mut data = page(6, &[0; 139]);
            data[144..148].copy_from_slice(&db.to_le_bytes());
            data[148..152].copy_from_slice(&peak.to_le_bytes());
            data
        };
        let usual = level(b"fLaC");
        assert!((usual - 0.355).abs() < 0.001);
        assert!((level(&head(-12., 1.2)) - 0.251).abs() < 0.001);
        assert!((level(&head(6., 0.8)) - 1.25).abs() < 0.001 && level(&head(6., 1.3)) == 1.);
        assert_eq!([level(&head(f32::NAN, 1.)), level(&head(90., 1.)), level(&head(0., 0.)), level(&page(2, b"\x01vorbis"))], [usual; 4]);
    }

    #[test]
    fn bounds_skip_metadata_page_and_trim_trailing_padding() {
        let mut data = page(6, b"spotify-metadata");
        let hdr = page(2, b"\x01vorbis\0\0\0\0\x02\x44\xac");
        let start = data.len();
        data.extend_from_slice(&hdr);
        let audio = page(0, b"audio-page-data");
        data.extend_from_slice(&audio);
        let end = data.len();
        data.extend_from_slice(&[0u8]);
        assert_eq!(ogg_stream_bounds(&data).unwrap(), (start, end));
    }

    #[test]
    fn bounds_include_full_last_page() {
        let hdr = page(2, b"\x01vorbis\0\0\0\0\x02\x44\xac");
        let mut data = hdr.clone();
        data.extend_from_slice(&page(0, &[1u8; 300]));
        let end = data.len();
        assert_eq!(ogg_stream_bounds(&data).unwrap(), (0, end));
    }

    #[test]
    fn reads_vorbis_ident_info() {
        // type=1, "vorbis", version=0, channels=2, rate=44100
        let mut payload = vec![1u8];
        payload.extend_from_slice(b"vorbis");
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.push(2);
        payload.extend_from_slice(&44100u32.to_le_bytes());
        payload.extend_from_slice(&[0u8; 20]);
        let data = page(2, &payload);
        assert_eq!(vorbis_info(&data).unwrap(), (44100, 2));
    }
}
