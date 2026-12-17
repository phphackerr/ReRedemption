use anyhow::{Result, ensure};
use infinitier_bik_decoder::{BikOutputFormat, BikStreamingDecoder};
use std::{
    io::Cursor,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
    time::Duration,
};

pub use infinitier_bik_decoder::{BikFrame, BikPixels};

use fast_image_resize::{
    FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer,
    images::{Image, ImageRef},
};

fn lanczos(
    resizer: &mut Resizer,
    video: &mut infinitier_bik_decoder::BikVideoFrame,
    [w, h]: [u32; 2],
) -> Result<()> {
    if [w, h] == [video.width, video.height] {
        return Ok(());
    }
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 33_554_432,
        "Invalid video output size {w}x{h}"
    );
    let BikPixels::Rgba(rgba) = &video.pixels else {
        anyhow::bail!("Expected RGBA video")
    };
    let src = ImageRef::new(video.width, video.height, rgba, PixelType::U8x4)?;
    let mut dst = Image::new(w, h, PixelType::U8x4);
    // Movies are opaque. Avoid alpha premultiplication and reuse the resizer's scratch buffers.
    let opts = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3))
        .use_alpha(false);
    resizer.resize(&src, &mut dst, &opts)?;
    video.pixels = BikPixels::Rgba(dst.into_vec());
    video.width = w;
    video.height = h;
    Ok(())
}

pub struct Movie {
    cpu_size: Option<Arc<Mutex<[u32; 2]>>>,
    pub duration_per_frame: Duration,
    frames: Receiver<Result<BikFrame>>,
}

impl Movie {
    pub fn open(name: String, bytes: Vec<u8>) -> Result<Self> {
        Self::open_with_cpu_size(name, bytes, None)
    }

    pub fn set_output_size(&self, size: [u32; 2]) {
        if let Some(target) = &self.cpu_size {
            *target.lock().unwrap() = size;
        }
    }

    pub fn open_with_cpu_size(
        name: String,
        bytes: Vec<u8>,
        output: Option<[u32; 2]>,
    ) -> Result<Self> {
        let cpu_size = output.map(|size| Arc::new(Mutex::new(size)));
        let worker_size = cpu_size.clone();
        let mut decoder = BikStreamingDecoder::new(Cursor::new(bytes), name)?
            .with_output_format(BikOutputFormat::Rgba);
        let duration_per_frame = Duration::from_micros(decoder.frame_duration_us().into());
        ensure!(!duration_per_frame.is_zero(), "invalid Bink frame rate");
        let (tx, frames) = mpsc::sync_channel(if output.is_some() { 2 } else { 4 });
        // Dropping the receiver on skip also releases a worker blocked on send.
        std::thread::Builder::new()
            .name("bink".into())
            .spawn(move || {
                let mut resizer = Resizer::new();
                loop {
                    match decoder.next_frame() {
                        Ok(Some(mut frame)) => {
                            if let Some(target) = &worker_size {
                                let size = *target.lock().unwrap();
                                if let Err(error) = lanczos(&mut resizer, &mut frame.video, size) {
                                    let _ = tx.send(Err(error));
                                    break;
                                }
                            }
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
            cpu_size,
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

    #[test]
    fn lanczos_preserves_solid_color_and_frame_duration() -> Result<()> {
        let mut frame = infinitier_bik_decoder::BikVideoFrame {
            width: 8,
            height: 6,
            duration_us: 40000,
            pixels: BikPixels::Rgba([43, 90, 147, 255].repeat(48)),
        };
        let mut resizer = Resizer::new();
        for size in [[15, 11], [32, 18], [8, 6]] {
            lanczos(&mut resizer, &mut frame, size)?;
            assert_eq!([frame.width, frame.height], size);
            assert_eq!(frame.duration_us, 40000);
            let BikPixels::Rgba(ref rgba) = frame.pixels else {
                panic!()
            };
            assert_eq!(rgba.len(), (size[0] * size[1] * 4) as usize);
            assert!(rgba.chunks_exact(4).all(|c| c == [43, 90, 147, 255]));
        }
        Ok(())
    }

    #[test]
    #[ignore = "set BIK_DIR to a local game Video directory"]
    fn cpu_movie_follows_window_size_and_keeps_audio() -> Result<()> {
        let input = std::fs::read_dir(std::env::var("BIK_DIR")?)?
            .flatten()
            .map(|entry| entry.path())
            .find(|p| {
                p.file_name()
                    .is_some_and(|s| s.eq_ignore_ascii_case("intro.bik"))
            })
            .unwrap();
        let movie = Movie::open_with_cpu_size(
            "intro.bik".into(),
            std::fs::read(input)?,
            Some([1280, 720]),
        )?;
        let first = movie.frames.recv()??;
        assert_eq!((first.video.width, first.video.height), (1280, 720));
        assert!(!first.audio.is_empty());
        movie.set_output_size([960, 540]);
        // Two queued frames and one in flight may still have the previous size.
        for _ in 0..4 {
            let next = movie.frames.recv()??;
            if (next.video.width, next.video.height) == (960, 540) {
                assert_eq!(first.video.duration_us, next.video.duration_us);
                return Ok(());
            }
        }
        anyhow::bail!("Resized frame never arrived")
    }
}
