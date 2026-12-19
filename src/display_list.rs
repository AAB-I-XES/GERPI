use crate::graphics::{draw_rect, draw_text_with_family};
use crate::image::RgbaImage;

#[derive(Debug, Clone)]
pub enum DisplayCommand {
    SolidRect {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        color: [u8; 4],
    },
    Text {
        x: i32,
        y: i32,
        text: String,
        size: i32,
        color: [u8; 4],
        font_family: Option<String>,
    },
    Image {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        image: RgbaImage,
    },
}

#[derive(Debug, Default, Clone)]
pub struct DisplayList {
    commands: Vec<DisplayCommand>,
}

impl DisplayList {
    pub fn push(&mut self, command: DisplayCommand) {
        self.commands.push(command);
    }

    pub fn paint(&self, frame: &mut [u8], width: i32, height: i32) {
        for command in &self.commands {
            match command {
                DisplayCommand::SolidRect {
                    x,
                    y,
                    width: rect_width,
                    height: rect_height,
                    color,
                } => draw_rect(
                    frame,
                    width,
                    height,
                    *x,
                    *y,
                    *rect_width,
                    *rect_height,
                    *color,
                ),
                DisplayCommand::Text {
                    x,
                    y,
                    text,
                    size,
                    color,
                    font_family,
                } => draw_text_with_family(
                    frame,
                    width,
                    height,
                    *x,
                    *y,
                    text,
                    *size,
                    *color,
                    font_family.as_deref(),
                ),
                DisplayCommand::Image {
                    x,
                    y,
                    width: dest_width,
                    height: dest_height,
                    image,
                } => {
                    draw_image(
                        frame,
                        width,
                        height,
                        *x,
                        *y,
                        *dest_width,
                        *dest_height,
                        image,
                    );
                }
            }
        }
    }
}

fn draw_image(
    frame: &mut [u8],
    target_width: i32,
    target_height: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    image: &RgbaImage,
) {
    if width <= 0 || height <= 0 || image.width == 0 || image.height == 0 {
        return;
    }
    for dy in 0..height {
        for dx in 0..width {
            let px = x + dx;
            let py = y + dy;
            if px < 0 || py < 0 || px >= target_width || py >= target_height {
                continue;
            }
            let sx = (dx as u32 * image.width / width as u32).min(image.width - 1);
            let sy = (dy as u32 * image.height / height as u32).min(image.height - 1);
            let source = ((sy * image.width + sx) * 4) as usize;
            let target = ((py * target_width + px) * 4) as usize;
            if source + 3 >= image.pixels.len() || target + 3 >= frame.len() {
                continue;
            }
            let alpha = u16::from(image.pixels[source + 3]);
            for channel in 0..3 {
                let foreground = u16::from(image.pixels[source + channel]);
                let background = u16::from(frame[target + channel]);
                frame[target + channel] =
                    ((foreground * alpha + background * (255 - alpha)) / 255) as u8;
            }
            frame[target + 3] = 255;
        }
    }
}
