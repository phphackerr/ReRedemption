use anyhow::{Result, ensure};
use infinitier_bik_decoder::{BikOutputFormat, BikStreamingDecoder};
use std::{
    io::Cursor,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

pub use infinitier_bik_decoder::{BikFrame, BikPixels};

pub struct Movie {
    pub duration_per_frame: Duration,
    frames: Receiver<Result<BikFrame>>,
}

impl Movie {
    pub fn open(name: String, bytes: Vec<u8>) -> Result<Self> {
        let mut decoder = BikStreamingDecoder::new(Cursor::new(bytes), name)?
            .with_output_format(BikOutputFormat::Rgba);
        let duration_per_frame = Duration::from_micros(decoder.frame_duration_us().into());
        ensure!(!duration_per_frame.is_zero(), "invalid Bink frame rate");
        let (tx, frames) = mpsc::sync_channel(4);
        // Dropping the receiver on skip also releases a worker blocked on send.
        std::thread::Builder::new()
            .name("bink".into())
            .spawn(move || {
                loop {
                    match decoder.next_frame() {
                        Ok(Some(frame)) => {
                            if tx.send(Ok(frame)).is_err() {
                                break;
                            }
                        }
                        Ok(None) => break,
                        Err(err) => {
                            let _ = tx.send(Err(err.into()));
                            break;
                        }
                    }
                }
            })?;
        Ok(Self {
            duration_per_frame,
            frames,
        })
    }

    pub fn try_frame(&self) -> Result<Result<BikFrame>, mpsc::TryRecvError> {
        self.frames.try_recv()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_truncated_header() {
        assert!(Movie::open("broken".into(), b"BIKi".to_vec()).is_err());
    }

    #[test]
    #[ignore = "set BIK_DIR to a local game Video directory"]
    fn decode_movies() -> Result<()> {
        for file in std::fs::read_dir(std::env::var("BIK_DIR")?)? {
            let path = file?.path();
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("bik"))
            {
                continue;
            }
            let bytes = std::fs::read(&path)?;
            let count = u32::from_le_bytes(bytes[8..12].try_into()?);
            let movie = Movie::open(path.display().to_string(), bytes)?;
            let mut samples = 0;
            for _ in 0..count {
                let frame = movie.frames.recv()??;
                assert!(
                    matches!(frame.video.pixels,BikPixels::Rgba(ref data) if data.len()==(frame.video.width*frame.video.height*4) as usize)
                );
                samples += frame.audio.iter().map(|a| a.samples.len()).sum::<usize>();
            }
            eprintln!("{path:?}: {count} frames, {samples} samples");
        }
        Ok(())
    }
}
