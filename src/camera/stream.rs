use super::{config::CameraConfig, Camera, Quality};
use std::{
    io::{Error, ErrorKind},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, BufReader},
    process::{Child, Command},
    time::{sleep, timeout},
};

const RETRY_DELAY: Duration = Duration::from_secs(2);
const FRAME_TIMEOUT: Duration = Duration::from_secs(20); // includes the connection to the camera
const READ_BUFFER_SIZE: usize = 64 * 1024;

const JPEG_END: [u8; 2] = [0xFF, 0xD9];

/// Stream from the camera whenever someone is watching: decoding is too expensive to be left running.
pub(super) async fn run(camera: Arc<Camera>) {
    let mut selected_quality = camera.quality.subscribe();

    loop {
        while camera.frames.receiver_count() == 0 {
            camera.viewer_joined.notified().await;
        }

        let quality = *selected_quality.borrow_and_update();

        let result = tokio::select! {
            result = stream_frames(&camera, quality) => result,
            _ = camera.frames.closed() => Ok(()), // no more viewers
            _ = selected_quality.changed() => Ok(()),
        };

        camera.frames.send_replace(None);

        if let Err(err) = result {
            eprintln!("Camera stream error: {err}");
            sleep(RETRY_DELAY).await;
        }
    }
}

/// Publish the camera frames until an error occurs. The pipeline is killed when this is dropped.
async fn stream_frames(camera: &Camera, quality: Quality) -> Result<(), Error> {
    let mut pipeline = spawn_pipeline(&camera.config, quality)?;
    let stdout = pipeline.stdout.take().expect("stdout is piped");
    let mut reader = BufReader::with_capacity(READ_BUFFER_SIZE, stdout);

    loop {
        let frame = timeout(FRAME_TIMEOUT, read_jpeg(&mut reader))
            .await
            .map_err(|_| Error::new(ErrorKind::TimedOut, "no frame received"))??;

        camera.frames.send_replace(Some(frame.into()));
    }
}

/// GStreamer runs in its own process, so it doesn't have to be available when (cross) compiling and
/// a decoder crash doesn't take the dashboard down.
fn spawn_pipeline(config: &CameraConfig, quality: Quality) -> Result<Child, Error> {
    Command::new("gst-launch-1.0")
        .arg("--quiet")
        .arg("rtspsrc")
        .arg(format!("location={}", gst_quote(&config.rtsp_url(quality))))
        .arg(format!("user-id={}", gst_quote(&config.user)))
        .arg(format!("user-pw={}", gst_quote(&config.password)))
        .args(["protocols=tcp", "latency=150"])
        // The camera also sends an audio stream
        .args(["!", "application/x-rtp,media=video"])
        // The codec depends on the camera settings, and may differ between its main and sub streams
        .args(["!", "decodebin"])
        // Skip images when the JPEG encoder can't keep up
        .args(["!", "queue", "leaky=downstream", "max-size-buffers=1"])
        .args(["max-size-bytes=0", "max-size-time=0"])
        .args(["!", "videoconvert", "!", "jpegenc", "quality=75"])
        .args(["!", "fdsink", "fd=1", "sync=false"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| Error::new(err.kind(), format!("failed to run gst-launch-1.0: {err}")))
}

/// Quote a property value for the GStreamer pipeline syntax.
fn gst_quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Read one image from a sequence of JPEGs. The end marker can't be found inside of the compressed
/// data, where 0xFF is always followed by 0x00 or a restart marker.
async fn read_jpeg<R: AsyncBufRead + Unpin>(reader: &mut R) -> Result<Vec<u8>, Error> {
    let mut frame = Vec::new();

    while !frame.ends_with(&JPEG_END) {
        if reader.read_until(JPEG_END[1], &mut frame).await? == 0 {
            return Err(Error::new(ErrorKind::UnexpectedEof, "GStreamer stopped"));
        }
    }

    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn splits_consecutive_jpegs() {
        // 0xD9 alone is regular data
        let first = [0xFF, 0xD8, 0x01, 0xD9, 0xFF, 0x00, 0xD9, 0xFF, 0xD9];
        let second = [0xFF, 0xD8, 0x02, 0xFF, 0xD9];
        let truncated = [0xFF, 0xD8, 0x03];
        let data = [&first[..], &second[..], &truncated[..]].concat();

        // Small buffer, for the markers to be split between reads
        let mut reader = BufReader::with_capacity(2, data.as_slice());

        assert_eq!(read_jpeg(&mut reader).await.unwrap(), first);
        assert_eq!(read_jpeg(&mut reader).await.unwrap(), second);
        assert!(read_jpeg(&mut reader).await.is_err());
    }

    #[test]
    fn quotes_gstreamer_values() {
        assert_eq!(gst_quote("a b!c"), r#""a b!c""#);
        assert_eq!(gst_quote(r#"a"b\c"#), r#""a\"b\\c""#);
    }
}
