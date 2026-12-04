//! The Bitmap layer's image: a PNG read and decoded on a thread of its own, never on the UI thread
//! (`docs/CODING_STANDARD.md`, Concurrency and the Render Loop), then handed over as an egui
//! texture.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::{fmt, fs, io, thread};

use eframe::egui::{self, ColorImage, TextureHandle, TextureId, TextureOptions, Vec2};

/// The image shown by the Bitmap layer, and the one being loaded.
#[derive(Default)]
pub struct BitmapImage {
    /// The path typed or dropped, shown in the panel.
    pub path: String,
    texture: Option<TextureHandle>,
    loading: Option<Receiver<Result<ColorImage, BitmapError>>>,
    error: Option<BitmapError>,
}

/// Why an image could not be shown.
#[derive(Debug)]
pub enum BitmapError {
    Read(io::Error),
    Decode(image::ImageError),
}

impl fmt::Display for BitmapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => write!(f, "cannot read the file: {error}"),
            Self::Decode(error) => write!(f, "not a PNG image StarVizion can read: {error}"),
        }
    }
}

impl std::error::Error for BitmapError {}

impl BitmapImage {
    /// Starts loading `path`; the current image stays until the new one is ready.
    pub fn load(&mut self, path: PathBuf, context: &egui::Context) {
        self.path = path.display().to_string();
        let (sender, receiver) = mpsc::channel();
        let repaint = context.clone();
        thread::spawn(move || {
            // WHY: a send fails only when the app has dropped the receiver because another image
            // was asked for meanwhile; this one is then not wanted.
            let _ = sender.send(read_png(&path));
            repaint.request_repaint();
        });
        self.loading = Some(receiver);
    }

    /// Takes a finished load, without blocking.
    pub fn poll(&mut self, context: &egui::Context) {
        let Some(receiver) = &self.loading else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                unreachable!("the loading thread always sends before it ends")
            }
        };
        self.loading = None;
        match result {
            Ok(image) => {
                tracing::info!(path = %self.path, "Bitmap image loaded");
                self.texture = Some(context.load_texture("bitmap", image, TextureOptions::LINEAR));
                self.error = None;
            }
            Err(error) => {
                tracing::warn!(path = %self.path, %error, "Bitmap image not loaded");
                self.error = Some(error);
            }
        }
    }

    /// The loaded image's texture and size in pixels.
    pub fn texture(&self) -> Option<(TextureId, Vec2)> {
        self.texture
            .as_ref()
            .map(|texture| (texture.id(), texture.size_vec2()))
    }

    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    pub fn error(&self) -> Option<&BitmapError> {
        self.error.as_ref()
    }
}

fn read_png(path: &Path) -> Result<ColorImage, BitmapError> {
    let bytes = fs::read(path).map_err(BitmapError::Read)?;
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .map_err(BitmapError::Decode)?
        .to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Ok(ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_a_read_error() {
        let result = read_png(Path::new("/nonexistent/starvizion-test.png"));
        assert!(matches!(result, Err(BitmapError::Read(_))));
    }

    #[test]
    fn a_png_decodes_to_its_size() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(3, 2, image::Rgba([255, 0, 0, 128]))
            .write_to(&mut io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let path = std::env::temp_dir().join(format!("starvizion-{}.png", std::process::id()));
        fs::write(&path, &png).unwrap();
        let image = read_png(&path);
        fs::remove_file(&path).unwrap();
        assert_eq!(image.unwrap().size, [3, 2]);
    }

    #[test]
    fn other_bytes_are_a_decode_error() {
        let path = std::env::temp_dir().join(format!("starvizion-{}.txt", std::process::id()));
        fs::write(&path, b"not a png").unwrap();
        let result = read_png(&path);
        fs::remove_file(&path).unwrap();
        assert!(matches!(result, Err(BitmapError::Decode(_))));
    }
}
