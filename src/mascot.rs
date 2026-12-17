//! Kapi, a small chibi with a navy bob, blue headphones, a hornbill feather clip and a mint "</>" hoodie,
//! with a change of clothes for coding, work, games and bedtime.
//! The faces are drawn ahead of time into one small picture strip that is built into the program,
//! decoded once at start and then only copied, so drawing her costs almost nothing.

use crate::gfx::{Image, Painter};

/// Side of one frame in the strip, in pixels.
const SIDE: i32 = 96;
/// One strip per outfit; only the one she wears is decoded, so a change of clothes costs no extra memory.
static STRIPS: [&[u8]; 5] = [
    include_bytes!("kapi.png"),
    include_bytes!("kapi-ngoding.png"),
    include_bytes!("kapi-kerja.png"),
    include_bytes!("kapi-game.png"),
    include_bytes!("kapi-tidur.png"),
];

/// What Kapi wears.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outfit {
    /// the mint "</>" hoodie
    Casual = 0,
    /// a dark hoodie and round glasses
    Coding = 1,
    /// a blazer, shirt and tie, no headphones
    Work = 2,
    /// a gaming jacket and a glowing headset with a microphone
    Game = 3,
    /// pyjamas and a nightcap
    Sleep = 4,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Face {
    Content = 0,
    Blink = 1,
    Sleep = 2,
    Confused = 3,
    Cry = 4,
    Happy = 5,
    Sing = 6,
    Surprised = 7,
    Muted = 8,
}
const FRAMES: i32 = 9;

pub struct Pose {
    pub face: Face,
    /// head tilt in degrees
    pub tilt: f32,
    /// vertical shift in pixels (bob or hop)
    pub dy: f32,
}

impl Default for Pose {
    fn default() -> Self {
        Pose { face: Face::Content, tilt: 0.0, dy: 0.0 }
    }
}

pub struct Sprites {
    img: Image,
    outfit: Outfit,
}

fn decode(o: Outfit) -> Option<Image> {
    let stream = unsafe { windows::Win32::UI::Shell::SHCreateMemStream(Some(STRIPS[o as usize]))? };
    let pixels = crate::gfx::decode_fit(&stream, SIDE * FRAMES, SIDE)?;
    Image::from_raw(SIDE * FRAMES, SIDE, pixels)
}

impl Sprites {
    pub fn load() -> Option<Sprites> {
        Some(Sprites { img: decode(Outfit::Casual)?, outfit: Outfit::Casual })
    }

    pub fn outfit(&self) -> Outfit {
        self.outfit
    }

    /// Changes her clothes. Returns false (and keeps the old ones) if the picture could not be read.
    pub fn set_outfit(&mut self, o: Outfit) -> bool {
        if o == self.outfit {
            return true;
        }
        match decode(o) {
            Some(img) => {
                self.img = img;
                self.outfit = o;
                true
            }
            None => false,
        }
    }

    /// Draws the face in the square box whose top-left corner is (x, y) and whose side is `s`.
    /// The tilt turns her around the middle of her shoulders, so she sways rather than spins.
    pub fn draw(&self, p: &Painter, x: f32, y: f32, s: f32, pose: &Pose) {
        let turn = pose.tilt.abs() > 0.05 || pose.dy.abs() > 0.05;
        if turn {
            p.transform(x + s * 0.5, y + s * 0.92, pose.tilt, 0.0, pose.dy);
        }
        let sx = pose.face as i32 * SIDE;
        p.image_part(&self.img, x, y, s, s, sx, 0, SIDE, SIDE);
        if turn {
            p.reset_transform();
        }
    }
}
