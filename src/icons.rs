use crate::canvas::*;
use crate::clip::{active_clip, clip_mask};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Play,
    Pause,
    Previous,
    Rewind,
    FastForward,
    Next,
    Shuffle,
    Repeat,
    OpenExternal,
    Volume,
    Share,
    VolumeMuted,
    Close,
    Search,
    Settings,
    ChevronDown,
    Plus,
    Cached,
    Lyrics,
    Heart,
    HeartFilled,
    Check,
    WindowMinimize,
    WindowMaximize,
    WindowRestore,
    PictureInPicture,
    Video,
    Comments,
    Station,
    Clock,
    Home,
    HomeFilled,
    List,
    People,
    PeopleFilled,
    Feed,
    FeedFilled,
    Playlist,
    PlaylistFilled,
    Stats,
    StatsFilled,
    Send,
    ChevronLeft,
    More,
    Link,
    Headphones,
    Upload,
    Download,
    Party,
    Picture,
    Grip,
    ChevronRight,
    AddReaction,
    Minus,
    Menu,
    Branch,
    ArrowUp,
    ArrowDown,
    ArrowRight,
    Sync,
    Alert,
    Lock,
    Star,
    Folder,
    Bolt,
    File,
    Audio,
    Archive,
    Code,
    Program,
    Repository,
    Fork,
    Computer,
    Monitor,
    Phone,
    Keyboard,
    QrCode,
    Wifi,
    Shield,
    Power,
    Terminal,
    Expand,
    Shrink,
}

fn icon_paths(icon: Icon) -> (Option<Path>, Option<Path>) {
    let mut fill = PathBuilder::new();
    let mut stroke = PathBuilder::new();
    match icon {
        Icon::Play => {
            fill.move_to(8.5, 5.0);
            fill.line_to(19.0, 12.0);
            fill.line_to(8.5, 19.0);
            fill.close();
        }
        Icon::Pause => {
            fill.push_rect(Rect::from_xywh(6.0, 5.0, 4.0, 14.0).unwrap());
            fill.push_rect(Rect::from_xywh(14.0, 5.0, 4.0, 14.0).unwrap());
        }
        Icon::Previous => {
            fill.push_rect(Rect::from_xywh(6.0, 5.0, 2.0, 14.0).unwrap());
            fill.move_to(20.0, 5.8);
            fill.line_to(20.0, 18.2);
            fill.line_to(10.0, 12.0);
            fill.close();
        }
        Icon::Next => {
            fill.push_rect(Rect::from_xywh(16.0, 5.0, 2.0, 14.0).unwrap());
            fill.move_to(4.0, 5.8);
            fill.line_to(4.0, 18.2);
            fill.line_to(14.0, 12.0);
            fill.close();
        }
        Icon::Shuffle => {
            stroke.move_to(3.0, 16.5);
            stroke.line_to(6.0, 16.5);
            stroke.cubic_to(9.0, 16.5, 10.0, 15.0, 12.0, 12.0);
            stroke.cubic_to(14.0, 9.0, 15.0, 7.5, 18.0, 7.5);
            stroke.line_to(21.0, 7.5);
            polyline(&mut stroke, &[(18.5, 5.0), (21.0, 7.5), (18.5, 10.0)]);
            stroke.move_to(3.0, 7.5);
            stroke.line_to(6.0, 7.5);
            stroke.cubic_to(7.6, 7.5, 8.6, 8.0, 9.6, 9.2);
            stroke.move_to(14.4, 14.8);
            stroke.cubic_to(15.4, 16.0, 16.4, 16.5, 18.0, 16.5);
            stroke.line_to(21.0, 16.5);
            polyline(&mut stroke, &[(18.5, 14.0), (21.0, 16.5), (18.5, 19.0)]);
        }
        Icon::Repeat => {
            stroke.move_to(4.0, 12.0);
            stroke.line_to(4.0, 10.0);
            stroke.quad_to(4.0, 7.0, 7.0, 7.0);
            stroke.line_to(20.0, 7.0);
            polyline(&mut stroke, &[(17.5, 4.5), (20.0, 7.0), (17.5, 9.5)]);
            stroke.move_to(20.0, 12.0);
            stroke.line_to(20.0, 14.0);
            stroke.quad_to(20.0, 17.0, 17.0, 17.0);
            stroke.line_to(4.0, 17.0);
            polyline(&mut stroke, &[(6.5, 14.5), (4.0, 17.0), (6.5, 19.5)]);
        }
        Icon::Rewind | Icon::FastForward => {
            let side = if icon == Icon::Rewind { 1.0 } else { -1.0 };
            let x = |dx: f32| 12.0 + side * dx;
            stroke.move_to(x(0.0), 4.5);
            stroke.cubic_to(x(4.418), 4.5, x(8.0), 8.082, x(8.0), 12.5);
            stroke.cubic_to(x(8.0), 16.918, x(4.418), 20.5, x(0.0), 20.5);
            stroke.cubic_to(x(-4.418), 20.5, x(-8.0), 16.918, x(-8.0), 12.5);
            stroke.quad_to(x(-8.0), 9.186, x(-5.657), 6.843);
            polyline(&mut stroke, &[(x(2.6), 2.0), (x(0.0), 4.5), (x(2.6), 7.0)]);
        }
        Icon::OpenExternal => {
            polyline(&mut stroke, &[(14.0, 4.0), (20.0, 4.0), (20.0, 10.0)]);
            polyline(&mut stroke, &[(20.0, 4.0), (11.0, 13.0)]);
            polyline(&mut stroke, &[(18.0, 14.0), (18.0, 20.0), (4.0, 20.0), (4.0, 6.0), (10.0, 6.0)]);
        }
        Icon::Share => {
            polyline(&mut stroke, &[(12.0, 14.5), (12.0, 3.5)]);
            polyline(&mut stroke, &[(8.0, 7.5), (12.0, 3.5), (16.0, 7.5)]);
            polyline(&mut stroke, &[(9.0, 10.0), (6.0, 10.0), (6.0, 20.5), (18.0, 20.5), (18.0, 10.0), (15.0, 10.0)]);
        }
        Icon::Volume | Icon::VolumeMuted => {
            fill.move_to(4.0, 9.0);
            fill.line_to(8.0, 9.0);
            fill.line_to(13.0, 5.0);
            fill.line_to(13.0, 19.0);
            fill.line_to(8.0, 15.0);
            fill.line_to(4.0, 15.0);
            fill.close();
            if icon == Icon::Volume {
                stroke.move_to(16.0, 9.0);
                stroke.quad_to(18.7, 12.0, 16.0, 15.0);
                stroke.move_to(18.5, 6.5);
                stroke.quad_to(23.3, 12.0, 18.5, 17.5);
            } else {
                polyline(&mut stroke, &[(16.5, 9.5), (21.5, 14.5)]);
                polyline(&mut stroke, &[(21.5, 9.5), (16.5, 14.5)]);
            }
        }
        Icon::Heart | Icon::HeartFilled => {
            let path = if icon == Icon::Heart { &mut stroke } else { &mut fill };
            path.move_to(12.0, 20.3);
            path.cubic_to(6.0, 16.0, 3.0, 12.6, 3.0, 9.2);
            path.cubic_to(3.0, 6.6, 5.0, 4.6, 7.6, 4.6);
            path.cubic_to(9.4, 4.6, 11.0, 5.6, 12.0, 7.1);
            path.cubic_to(13.0, 5.6, 14.6, 4.6, 16.4, 4.6);
            path.cubic_to(19.0, 4.6, 21.0, 6.6, 21.0, 9.2);
            path.cubic_to(21.0, 12.6, 18.0, 16.0, 12.0, 20.3);
            path.close();
        }
        Icon::Lyrics => {
            push_rounded_rect(&mut stroke, 9.0, 2.5, 6.0, 11.0, 3.0);
            stroke.move_to(5.5, 11.0);
            stroke.cubic_to(5.5, 15.2, 8.4, 17.8, 12.0, 17.8);
            stroke.cubic_to(15.6, 17.8, 18.5, 15.2, 18.5, 11.0);
            polyline(&mut stroke, &[(12.0, 17.8), (12.0, 21.0)]);
            polyline(&mut stroke, &[(8.5, 21.0), (15.5, 21.0)]);
        }
        Icon::Comments => {
            stroke.move_to(7.0, 4.5);
            stroke.line_to(17.0, 4.5);
            stroke.quad_to(20.5, 4.5, 20.5, 8.0);
            stroke.line_to(20.5, 13.0);
            stroke.quad_to(20.5, 16.5, 17.0, 16.5);
            stroke.line_to(11.0, 16.5);
            stroke.line_to(6.5, 20.0);
            stroke.line_to(6.5, 16.5);
            stroke.quad_to(3.5, 16.0, 3.5, 13.0);
            stroke.line_to(3.5, 8.0);
            stroke.quad_to(3.5, 4.5, 7.0, 4.5);
            stroke.close();
        }
        Icon::Station => {
            if let Some(dot) = PathBuilder::from_circle(12.0, 12.0, 2.2) {
                fill.push_path(&dot);
            }
            stroke.move_to(8.0, 8.0);
            stroke.quad_to(5.0, 12.0, 8.0, 16.0);
            stroke.move_to(16.0, 8.0);
            stroke.quad_to(19.0, 12.0, 16.0, 16.0);
            stroke.move_to(5.0, 5.0);
            stroke.quad_to(-0.5, 12.0, 5.0, 19.0);
            stroke.move_to(19.0, 5.0);
            stroke.quad_to(24.5, 12.0, 19.0, 19.0);
        }
        Icon::Download => {
            polyline(&mut stroke, &[(12.0, 4.5), (12.0, 15.0)]);
            polyline(&mut stroke, &[(7.5, 10.5), (12.0, 15.0), (16.5, 10.5)]);
            polyline(&mut stroke, &[(4.5, 14.5), (4.5, 19.5), (19.5, 19.5), (19.5, 14.5)]);
        }
        Icon::Upload => {
            polyline(&mut stroke, &[(12.0, 15.0), (12.0, 4.5)]);
            polyline(&mut stroke, &[(7.5, 9.0), (12.0, 4.5), (16.5, 9.0)]);
            polyline(&mut stroke, &[(4.5, 14.5), (4.5, 19.5), (19.5, 19.5), (19.5, 14.5)]);
        }
        Icon::Home => {
            polyline(&mut stroke, &[(4.0, 11.0), (12.0, 4.5), (20.0, 11.0)]);
            polyline(&mut stroke, &[(6.5, 9.5), (6.5, 19.5), (17.5, 19.5), (17.5, 9.5)]);
            polyline(&mut stroke, &[(10.3, 19.5), (10.3, 14.5), (13.7, 14.5), (13.7, 19.5)]);
        }
        Icon::HomeFilled => {
            polyline(&mut fill, &[(12.0, 4.0), (20.5, 10.8), (18.0, 10.8), (18.0, 20.0), (14.0, 20.0), (14.0, 15.0), (10.0, 15.0), (10.0, 20.0), (6.0, 20.0), (6.0, 10.8), (3.5, 10.8)]);
            fill.close();
        }
        Icon::Feed | Icon::FeedFilled => {
            if let Some(ring) = PathBuilder::from_circle(12.0, 12.0, 8.8) {
                stroke.push_path(&ring);
            }
            let path = if icon == Icon::Feed { &mut stroke } else { &mut fill };
            polyline(path, &[(15.8, 8.2), (13.6, 13.6), (8.2, 15.8), (10.4, 10.4)]);
            path.close();
        }
        Icon::Playlist | Icon::PlaylistFilled => {
            polyline(&mut stroke, &[(4.0, 6.5), (16.0, 6.5)]);
            polyline(&mut stroke, &[(4.0, 11.5), (16.0, 11.5)]);
            polyline(&mut stroke, &[(4.0, 16.5), (10.5, 16.5)]);
            let mark = &[(14.0, 13.5), (20.5, 17.0), (14.0, 20.5)];
            if icon == Icon::PlaylistFilled {
                polyline(&mut fill, mark);
                fill.close();
            } else {
                polyline(&mut stroke, mark);
                stroke.close();
            }
        }
        Icon::Stats | Icon::StatsFilled => {
            let path = if icon == Icon::Stats { &mut stroke } else { &mut fill };
            for (left, top) in [(4.5, 12.5), (10.25, 4.5), (16.0, 9.0)] {
                polyline(path, &[(left, 19.5), (left, top), (left + 3.5, top), (left + 3.5, 19.5)]);
                path.close();
            }
        }
        Icon::List => {
            polyline(&mut stroke, &[(5.0, 7.0), (19.0, 7.0)]);
            polyline(&mut stroke, &[(5.0, 12.0), (16.0, 12.0)]);
            polyline(&mut stroke, &[(5.0, 17.0), (13.0, 17.0)]);
        }
        Icon::Clock => {
            if let Some(face) = PathBuilder::from_circle(12.0, 12.0, 8.5) {
                stroke.push_path(&face);
            }
            polyline(&mut stroke, &[(12.0, 7.5), (12.0, 12.0), (15.0, 14.0)]);
        }
        Icon::WindowMinimize => {
            polyline(&mut stroke, &[(6.0, 12.0), (18.0, 12.0)]);
        }
        Icon::WindowMaximize => {
            polyline(&mut stroke, &[(6.5, 6.5), (17.5, 6.5), (17.5, 17.5), (6.5, 17.5), (6.5, 6.5)]);
        }
        Icon::PictureInPicture => {
            polyline(&mut stroke, &[(3.5, 5.5), (20.5, 5.5), (20.5, 18.5), (3.5, 18.5), (3.5, 5.5)]);
            polyline(&mut fill, &[(11.5, 11.5), (18.0, 11.5), (18.0, 16.0), (11.5, 16.0)]);
            fill.close();
        }
        Icon::Video => {
            push_rounded_rect(&mut stroke, 2.5, 4.5, 19.0, 15.0, 3.5);
            polyline(&mut fill, &[(9.5, 8.0), (16.5, 12.0), (9.5, 16.0)]);
            fill.close();
        }
        Icon::WindowRestore => {
            polyline(&mut stroke, &[(6.0, 9.0), (15.0, 9.0), (15.0, 18.0), (6.0, 18.0), (6.0, 9.0)]);
            polyline(&mut stroke, &[(9.0, 9.0), (9.0, 6.0), (18.0, 6.0), (18.0, 15.0), (15.0, 15.0)]);
        }
        Icon::Close => {
            polyline(&mut stroke, &[(6.0, 6.0), (18.0, 18.0)]);
            polyline(&mut stroke, &[(18.0, 6.0), (6.0, 18.0)]);
        }
        Icon::Settings => {
            let radius_at = |degrees: f32| {
                let off = (degrees.rem_euclid(45.0) - 22.5).abs();
                let blend = ((22.5 - off - 7.5) / 6.0).clamp(0.0, 1.0);
                8.0 + 2.4 * (1.0 - blend)
            };
            for step in 0..=180 {
                let degrees = step as f32 * 2.0;
                let (sin, cos) = degrees.to_radians().sin_cos();
                let radius = radius_at(degrees);
                let (x, y) = (12.0 + radius * cos, 12.0 + radius * sin);
                if step == 0 { fill.move_to(x, y) } else { fill.line_to(x, y) }
            }
            fill.close();
            for step in 0..=72 {
                let (sin, cos) = (-(step as f32) * 5.0).to_radians().sin_cos();
                let (x, y) = (12.0 + 3.3 * cos, 12.0 + 3.3 * sin);
                if step == 0 { fill.move_to(x, y) } else { fill.line_to(x, y) }
            }
            fill.close();
        }
        Icon::ChevronDown => {
            polyline(&mut stroke, &[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]);
        }
        Icon::Plus => {
            polyline(&mut stroke, &[(12.0, 5.0), (12.0, 19.0)]);
            polyline(&mut stroke, &[(5.0, 12.0), (19.0, 12.0)]);
        }
        Icon::Cached => {
            polyline(&mut stroke, &[(12.0, 4.0), (12.0, 14.0)]);
            polyline(&mut stroke, &[(7.5, 9.5), (12.0, 14.0), (16.5, 9.5)]);
            polyline(&mut stroke, &[(5.0, 15.0), (5.0, 19.0), (19.0, 19.0), (19.0, 15.0)]);
        }
        Icon::Check => {
            polyline(&mut stroke, &[(5.5, 12.5), (10.0, 17.0), (18.5, 7.5)]);
        }
        Icon::Search => {
            stroke.push_circle(11.0, 11.0, 7.0);
            polyline(&mut stroke, &[(20.0, 20.0), (16.5, 16.5)]);
        }
        Icon::People => {
            stroke.push_circle(9.0, 8.0, 3.5);
            stroke.move_to(2.5, 20.0);
            stroke.cubic_to(2.5, 16.0, 5.5, 13.5, 9.0, 13.5);
            stroke.cubic_to(12.5, 13.5, 15.5, 16.0, 15.5, 20.0);
            stroke.move_to(15.0, 4.8);
            stroke.cubic_to(17.0, 5.0, 18.5, 6.4, 18.5, 8.3);
            stroke.cubic_to(18.5, 10.2, 17.0, 11.6, 15.0, 11.8);
            stroke.move_to(17.5, 14.0);
            stroke.cubic_to(19.9, 14.8, 21.5, 17.0, 21.5, 20.0);
        }
        Icon::PeopleFilled => {
            fill.push_circle(9.0, 8.0, 3.7);
            fill.move_to(2.5, 20.0);
            fill.cubic_to(2.5, 16.0, 5.5, 13.4, 9.0, 13.4);
            fill.cubic_to(12.5, 13.4, 15.5, 16.0, 15.5, 20.0);
            fill.close();
            fill.push_circle(16.4, 8.4, 3.0);
            fill.move_to(15.6, 13.6);
            fill.cubic_to(19.3, 13.8, 21.5, 16.4, 21.5, 20.0);
            fill.line_to(17.3, 20.0);
            fill.cubic_to(17.3, 17.4, 16.7, 15.3, 15.6, 13.6);
            fill.close();
        }
        Icon::Send => {
            polyline(&mut stroke, &[(21.0, 3.0), (3.5, 10.0), (10.5, 13.5), (14.0, 20.5), (21.0, 3.0)]);
            polyline(&mut stroke, &[(21.0, 3.0), (10.5, 13.5)]);
        }
        Icon::ChevronLeft => {
            polyline(&mut stroke, &[(15.0, 5.0), (8.0, 12.0), (15.0, 19.0)]);
        }
        Icon::More => {
            fill.push_circle(5.0, 12.0, 1.8);
            fill.push_circle(12.0, 12.0, 1.8);
            fill.push_circle(19.0, 12.0, 1.8);
        }
        Icon::Link => {
            stroke.move_to(10.5, 13.5);
            stroke.cubic_to(11.8, 14.8, 13.9, 14.8, 15.2, 13.5);
            stroke.line_to(19.0, 9.7);
            stroke.cubic_to(20.3, 8.4, 20.3, 6.3, 19.0, 5.0);
            stroke.cubic_to(17.7, 3.7, 15.6, 3.7, 14.3, 5.0);
            stroke.line_to(12.8, 6.5);
            stroke.move_to(13.5, 10.5);
            stroke.cubic_to(12.2, 9.2, 10.1, 9.2, 8.8, 10.5);
            stroke.line_to(5.0, 14.3);
            stroke.cubic_to(3.7, 15.6, 3.7, 17.7, 5.0, 19.0);
            stroke.cubic_to(6.3, 20.3, 8.4, 20.3, 9.7, 19.0);
            stroke.line_to(11.2, 17.5);
        }
        Icon::Headphones => {
            stroke.move_to(4.0, 15.0);
            stroke.line_to(4.0, 12.0);
            stroke.cubic_to(4.0, 7.6, 7.6, 4.0, 12.0, 4.0);
            stroke.cubic_to(16.4, 4.0, 20.0, 7.6, 20.0, 12.0);
            stroke.line_to(20.0, 15.0);
            fill.push_rect(Rect::from_xywh(3.0, 13.5, 4.5, 7.0).unwrap());
            fill.push_rect(Rect::from_xywh(16.5, 13.5, 4.5, 7.0).unwrap());
        }
        Icon::Party => {
            stroke.move_to(3.5, 11.5);
            stroke.cubic_to(3.5, 6.0, 7.3, 2.8, 12.0, 2.8);
            stroke.cubic_to(16.7, 2.8, 20.5, 6.0, 20.5, 11.5);
            fill.push_rect(Rect::from_xywh(2.0, 9.5, 3.0, 4.5).unwrap());
            fill.push_rect(Rect::from_xywh(19.0, 9.5, 3.0, 4.5).unwrap());
            stroke.push_circle(9.0, 11.5, 2.5);
            stroke.push_circle(15.0, 11.5, 2.5);
            stroke.move_to(4.5, 21.0);
            stroke.cubic_to(4.5, 18.2, 6.5, 16.6, 9.0, 16.6);
            stroke.cubic_to(11.5, 16.6, 13.5, 18.2, 13.5, 21.0);
            stroke.move_to(13.2, 17.1);
            stroke.cubic_to(13.8, 16.8, 14.4, 16.6, 15.0, 16.6);
            stroke.cubic_to(17.5, 16.6, 19.5, 18.2, 19.5, 21.0);
        }
        Icon::Picture => {
            polyline(&mut stroke, &[(3.5, 5.0), (20.5, 5.0), (20.5, 19.0), (3.5, 19.0), (3.5, 5.0)]);
            polyline(&mut stroke, &[(3.5, 16.5), (9.0, 11.0), (14.0, 16.0), (16.5, 13.5), (20.5, 17.5)]);
            fill.push_circle(15.5, 9.0, 1.6);
        }
        Icon::Grip => {
            for y in [6.0, 12.0, 18.0] {
                fill.push_circle(9.0, y, 1.6);
                fill.push_circle(15.0, y, 1.6);
            }
        }
        Icon::ChevronRight => {
            polyline(&mut stroke, &[(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)]);
        }
        Icon::AddReaction => {
            stroke.move_to(20.0, 13.0);
            stroke.cubic_to(19.5, 17.5, 15.8, 21.0, 11.0, 21.0);
            stroke.cubic_to(6.0, 21.0, 2.0, 17.0, 2.0, 12.0);
            stroke.cubic_to(2.0, 7.0, 6.0, 3.0, 11.0, 3.0);
            stroke.cubic_to(11.8, 3.0, 12.6, 3.1, 13.3, 3.3);
            fill.push_circle(8.0, 10.5, 1.4);
            fill.push_circle(14.0, 10.5, 1.4);
            stroke.move_to(7.0, 14.5);
            stroke.cubic_to(8.0, 16.3, 9.4, 17.0, 11.0, 17.0);
            stroke.cubic_to(12.6, 17.0, 14.0, 16.3, 15.0, 14.5);
            polyline(&mut stroke, &[(19.0, 2.0), (19.0, 9.0)]);
            polyline(&mut stroke, &[(15.5, 5.5), (22.5, 5.5)]);
        }
        Icon::Minus => {
            polyline(&mut stroke, &[(5.0, 12.0), (19.0, 12.0)]);
        }
        Icon::Menu => {
            for y in [7.0, 12.0, 17.0] {
                polyline(&mut stroke, &[(5.0, y), (19.0, y)]);
            }
        }
        Icon::Branch => {
            stroke.push_circle(7.0, 5.5, 2.4);
            stroke.push_circle(7.0, 18.5, 2.4);
            stroke.push_circle(17.0, 7.5, 2.4);
            polyline(&mut stroke, &[(7.0, 7.9), (7.0, 16.1)]);
            stroke.move_to(17.0, 9.9);
            stroke.cubic_to(17.0, 13.6, 7.0, 11.6, 7.0, 16.1);
        }
        Icon::ArrowUp => {
            polyline(&mut stroke, &[(12.0, 19.0), (12.0, 5.0)]);
            polyline(&mut stroke, &[(6.0, 11.0), (12.0, 5.0), (18.0, 11.0)]);
        }
        Icon::ArrowDown => {
            polyline(&mut stroke, &[(12.0, 5.0), (12.0, 19.0)]);
            polyline(&mut stroke, &[(6.0, 13.0), (12.0, 19.0), (18.0, 13.0)]);
        }
        Icon::ArrowRight => {
            polyline(&mut stroke, &[(5.0, 12.0), (19.0, 12.0)]);
            polyline(&mut stroke, &[(13.0, 6.0), (19.0, 12.0), (13.0, 18.0)]);
        }
        Icon::Sync => {
            for step in 0..=29 {
                let degrees = -35.0 - step as f32 * 10.0;
                let (sin, cos) = degrees.to_radians().sin_cos();
                let (x, y) = (12.0 + 7.5 * cos, 12.0 + 7.5 * sin);
                if step == 0 { stroke.move_to(x, y) } else { stroke.line_to(x, y) }
            }
            polyline(&mut stroke, &[(19.5, 3.5), (19.5, 8.5), (14.5, 8.5)]);
        }
        Icon::Alert => {
            polyline(&mut stroke, &[(12.0, 5.0), (12.0, 13.5)]);
            fill.push_circle(12.0, 18.3, 1.5);
        }
        Icon::Lock => {
            polyline(&mut stroke, &[(5.5, 11.0), (18.5, 11.0), (18.5, 20.0), (5.5, 20.0), (5.5, 11.0)]);
            stroke.move_to(8.5, 11.0);
            stroke.line_to(8.5, 8.0);
            stroke.cubic_to(8.5, 3.4, 15.5, 3.4, 15.5, 8.0);
            stroke.line_to(15.5, 11.0);
            fill.push_circle(12.0, 15.5, 1.4);
        }
        Icon::Star => {
            let points = [
                (12.0, 4.0), (14.12, 9.59), (20.08, 9.87), (15.42, 13.61), (17.0, 19.38),
                (12.0, 16.1), (7.0, 19.38), (8.58, 13.61), (3.92, 9.87), (9.88, 9.59), (12.0, 4.0),
            ];
            polyline(&mut stroke, &points);
            stroke.close();
        }
        Icon::Folder => {
            polyline(&mut stroke, &[(3.5, 18.5), (3.5, 5.5), (9.5, 5.5), (11.5, 8.0), (20.5, 8.0), (20.5, 18.5), (3.5, 18.5)]);
        }
        Icon::Bolt => {
            polyline(&mut fill, &[(13.5, 3.0), (5.5, 13.5), (11.0, 13.5), (10.0, 21.0), (18.5, 10.0), (12.8, 10.0), (13.5, 3.0)]);
            fill.close();
        }
        Icon::File => {
            polyline(&mut stroke, &[(13.5, 3.5), (6.0, 3.5), (6.0, 20.5), (18.0, 20.5), (18.0, 8.0), (13.5, 3.5), (13.5, 8.0), (18.0, 8.0)]);
        }
        Icon::Audio => {
            fill.push_circle(7.5, 17.5, 2.6);
            fill.push_circle(16.5, 15.5, 2.6);
            polyline(&mut stroke, &[(10.0, 17.5), (10.0, 6.0), (19.0, 4.0), (19.0, 15.5)]);
        }
        Icon::Archive => {
            polyline(&mut stroke, &[(3.5, 4.5), (20.5, 4.5), (20.5, 9.0), (3.5, 9.0), (3.5, 4.5)]);
            polyline(&mut stroke, &[(5.0, 9.0), (5.0, 19.5), (19.0, 19.5), (19.0, 9.0)]);
            polyline(&mut stroke, &[(10.0, 13.0), (14.0, 13.0)]);
        }
        Icon::Code => {
            polyline(&mut stroke, &[(8.5, 7.0), (3.5, 12.0), (8.5, 17.0)]);
            polyline(&mut stroke, &[(15.5, 7.0), (20.5, 12.0), (15.5, 17.0)]);
        }
        Icon::Program => {
            polyline(&mut stroke, &[(3.5, 5.0), (20.5, 5.0), (20.5, 19.0), (3.5, 19.0), (3.5, 5.0)]);
            polyline(&mut stroke, &[(3.5, 9.5), (20.5, 9.5)]);
        }
        Icon::Repository => {
            stroke.move_to(6.0, 18.0);
            stroke.line_to(6.0, 6.5);
            stroke.cubic_to(6.0, 5.1, 6.9, 4.5, 8.2, 4.5);
            for (x, y) in [(18.5, 4.5), (18.5, 16.0), (8.2, 16.0)] {
                stroke.line_to(x, y);
            }
            stroke.cubic_to(6.9, 16.0, 6.0, 16.8, 6.0, 18.0);
            stroke.cubic_to(6.0, 19.2, 6.9, 20.0, 8.0, 20.0);
            polyline(&mut stroke, &[(9.5, 16.0), (9.5, 21.0), (11.0, 19.8), (12.5, 21.0), (12.5, 16.0)]);
        }
        Icon::Computer => {
            polyline(&mut stroke, &[(4.0, 5.0), (20.0, 5.0), (20.0, 15.5), (4.0, 15.5), (4.0, 5.0)]);
            polyline(&mut stroke, &[(12.0, 15.5), (12.0, 19.5)]);
            polyline(&mut stroke, &[(8.0, 19.5), (16.0, 19.5)]);
        }
        Icon::Fork => {
            stroke.push_circle(7.0, 5.5, 2.4);
            stroke.push_circle(17.0, 5.5, 2.4);
            stroke.push_circle(12.0, 18.5, 2.4);
            stroke.move_to(7.0, 7.9);
            stroke.line_to(7.0, 9.0);
            stroke.cubic_to(7.0, 11.4, 12.0, 10.8, 12.0, 13.4);
            stroke.line_to(12.0, 16.1);
            stroke.move_to(17.0, 7.9);
            stroke.line_to(17.0, 9.0);
            stroke.cubic_to(17.0, 11.4, 12.0, 10.8, 12.0, 13.4);
        }
        Icon::Monitor => {
            polyline(&mut stroke, &[(3.5, 4.5), (20.5, 4.5), (20.5, 16.0), (3.5, 16.0), (3.5, 4.5)]);
            polyline(&mut stroke, &[(12.0, 16.0), (12.0, 19.5)]);
            polyline(&mut stroke, &[(7.5, 19.5), (16.5, 19.5)]);
        }
        Icon::Phone => {
            polyline(&mut stroke, &[(7.0, 3.5), (17.0, 3.5), (17.0, 20.5), (7.0, 20.5), (7.0, 3.5)]);
            polyline(&mut stroke, &[(10.5, 17.5), (13.5, 17.5)]);
        }
        Icon::Keyboard => {
            polyline(&mut stroke, &[(3.5, 6.5), (20.5, 6.5), (20.5, 17.5), (3.5, 17.5), (3.5, 6.5)]);
            polyline(&mut stroke, &[(6.5, 10.0), (7.5, 10.0)]);
            polyline(&mut stroke, &[(10.0, 10.0), (11.0, 10.0)]);
            polyline(&mut stroke, &[(13.5, 10.0), (14.5, 10.0)]);
            polyline(&mut stroke, &[(17.0, 10.0), (17.5, 10.0)]);
            polyline(&mut stroke, &[(7.5, 14.0), (16.5, 14.0)]);
        }
        Icon::QrCode => {
            polyline(&mut stroke, &[(4.0, 4.0), (10.0, 4.0), (10.0, 10.0), (4.0, 10.0), (4.0, 4.0)]);
            polyline(&mut stroke, &[(14.0, 4.0), (20.0, 4.0), (20.0, 10.0), (14.0, 10.0), (14.0, 4.0)]);
            polyline(&mut stroke, &[(4.0, 14.0), (10.0, 14.0), (10.0, 20.0), (4.0, 20.0), (4.0, 14.0)]);
            polyline(&mut stroke, &[(14.0, 14.0), (16.5, 14.0), (16.5, 16.5)]);
            polyline(&mut stroke, &[(20.0, 14.0), (20.0, 20.0), (14.0, 20.0)]);
        }
        Icon::Wifi => {
            stroke.move_to(3.5, 8.8);
            stroke.cubic_to(8.2, 4.5, 15.8, 4.5, 20.5, 8.8);
            stroke.move_to(6.8, 12.2);
            stroke.cubic_to(9.8, 9.5, 14.2, 9.5, 17.2, 12.2);
            stroke.move_to(10.0, 15.6);
            stroke.cubic_to(11.1, 14.6, 12.9, 14.6, 14.0, 15.6);
            fill.push_circle(12.0, 19.0, 1.3);
        }
        Icon::Shield => {
            polyline(&mut stroke, &[(12.0, 3.5), (19.0, 6.2), (19.0, 11.8), (12.0, 20.5), (5.0, 11.8), (5.0, 6.2), (12.0, 3.5)]);
        }
        Icon::Power => {
            polyline(&mut stroke, &[(12.0, 3.5), (12.0, 11.5)]);
            stroke.move_to(7.5, 6.2);
            stroke.cubic_to(4.2, 8.8, 4.4, 14.2, 7.6, 17.4);
            stroke.cubic_to(10.2, 20.0, 13.8, 20.0, 16.4, 17.4);
            stroke.cubic_to(19.6, 14.2, 19.8, 8.8, 16.5, 6.2);
        }
        Icon::Terminal => {
            polyline(&mut stroke, &[(3.5, 5.0), (20.5, 5.0), (20.5, 19.0), (3.5, 19.0), (3.5, 5.0)]);
            polyline(&mut stroke, &[(7.0, 9.5), (10.0, 12.0), (7.0, 14.5)]);
            polyline(&mut stroke, &[(12.0, 14.5), (16.5, 14.5)]);
        }
        Icon::Expand => {
            polyline(&mut stroke, &[(14.5, 4.5), (19.5, 4.5), (19.5, 9.5)]);
            polyline(&mut stroke, &[(19.5, 4.5), (13.8, 10.2)]);
            polyline(&mut stroke, &[(9.5, 19.5), (4.5, 19.5), (4.5, 14.5)]);
            polyline(&mut stroke, &[(4.5, 19.5), (10.2, 13.8)]);
        }
        Icon::Shrink => {
            polyline(&mut stroke, &[(14.0, 5.0), (14.0, 10.0), (19.0, 10.0)]);
            polyline(&mut stroke, &[(14.0, 10.0), (19.5, 4.5)]);
            polyline(&mut stroke, &[(10.0, 19.0), (10.0, 14.0), (5.0, 14.0)]);
            polyline(&mut stroke, &[(10.0, 14.0), (4.5, 19.5)]);
        }
    }
    (fill.finish(), stroke.finish())
}

fn polyline(builder: &mut PathBuilder, points: &[(f32, f32)]) {
    builder.move_to(points[0].0, points[0].1);
    for &(x, y) in &points[1..] {
        builder.line_to(x, y);
    }
}

#[derive(Default)]
struct FastHasher(u64);

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517C_C1B7_2722_0A95);
    }

    fn write_u16(&mut self, value: u16) {
        self.write_u64(value as u64);
    }

    fn write_u8(&mut self, value: u8) {
        self.write_u64(value as u64);
    }
}

type IconKey = (u8, u16, u8, u8, u8);

struct IconMask {
    offset_x: i32,
    offset_y: i32,
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}

const ICON_CACHE_LIMIT: usize = 256;

thread_local! {
    static ICON_PATHS: RefCell<Vec<Option<(Option<Path>, Option<Path>)>>> = const { RefCell::new(Vec::new()) };
    static ICON_MASKS: RefCell<HashMap<IconKey, IconMask, BuildHasherDefault<FastHasher>>> = RefCell::new(HashMap::default());
    static ICON_SCRATCH: RefCell<Vec<Pixmap>> = const { RefCell::new(Vec::new()) };
}

pub fn forget_icons() {
    ICON_MASKS.with(|masks| masks.borrow_mut().clear());
    ICON_SCRATCH.with(|scratch| scratch.borrow_mut().clear());
}

fn with_icon_paths<R>(icon: Icon, f: impl FnOnce(Option<&Path>, Option<&Path>) -> R) -> R {
    ICON_PATHS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let index = icon as usize;
        if cache.len() <= index {
            cache.resize_with(index + 1, || None);
        }
        let pair = cache[index].get_or_insert_with(|| icon_paths(icon));
        f(pair.0.as_ref(), pair.1.as_ref())
    })
}

pub fn draw_icon(pixmap: &mut Pixmap, icon: Icon, cx: f32, cy: f32, size: f32, color: Color) {
    draw_icon_turned(pixmap, icon, cx, cy, size, color, 0.0);
}

pub fn draw_icon_turned(pixmap: &mut Pixmap, icon: Icon, cx: f32, cy: f32, size: f32, color: Color, degrees: f32) {
    let alpha = color.alpha();
    if alpha <= 0.002 || size <= 0.0 {
        return;
    }
    let angle_key = if degrees == 0.0 {
        Some(0u8)
    } else if (degrees - 180.0).abs() < 0.01 {
        Some(1u8)
    } else {
        None
    };
    if let Some(angle_key) = angle_key.filter(|_| size <= 96.0) {
        let side = (size * 1.2).ceil() as u32 + 4;
        let origin_x = cx - side as f32 / 2.0;
        let origin_y = cy - side as f32 / 2.0;
        let qx = (origin_x * 4.0).round() as i32;
        let qy = (origin_y * 4.0).round() as i32;
        let left = qx.div_euclid(4);
        let top = qy.div_euclid(4);
        let sub_x = (qx - left * 4) as u8;
        let sub_y = (qy - top * 4) as u8;
        let size_key = (size * 4.0).round().max(1.0) as u16;
        let key = (icon as u8, size_key, sub_x, sub_y, angle_key);
        let premultiplied = color.premultiply().to_color_u8();
        ICON_MASKS.with(|masks| {
            let mut masks = masks.borrow_mut();
            if masks.len() >= ICON_CACHE_LIMIT && !masks.contains_key(&key) {
                masks.clear();
            }
            let mask = masks.entry(key).or_insert_with(|| {
                let snapped_size = size_key as f32 / 4.0;
                let snapped_degrees = if angle_key == 1 { 180.0 } else { 0.0 };
                rasterize_icon_mask(icon, side, side as f32 / 2.0 + sub_x as f32 / 4.0, side as f32 / 2.0 + sub_y as f32 / 4.0, snapped_size, snapped_degrees)
            });
            blend_icon_mask(pixmap, mask, left + mask.offset_x, top + mask.offset_y, premultiplied);
        });
        return;
    }
    if alpha >= 0.996 || size > 96.0 {
        return draw_icon_opaque(pixmap, icon, cx, cy, size, color, degrees);
    }
    let side = (size * 1.2).ceil() as u32 + 4;
    let (left, top) = ((cx - side as f32 / 2.0).floor(), (cy - side as f32 / 2.0).floor());
    let mut opaque = color;
    opaque.set_alpha(1.0);
    ICON_SCRATCH.with(|scratch| {
        let mut scratch = scratch.borrow_mut();
        let at = match scratch.iter().position(|p| p.width() == side) {
            Some(at) => at,
            None => {
                let Some(fresh) = Pixmap::new(side, side) else { return };
                if scratch.len() >= 16 {
                    scratch.remove(0);
                }
                scratch.push(fresh);
                scratch.len() - 1
            }
        };
        let square = &mut scratch[at];
        square.fill(Color::TRANSPARENT);
        draw_icon_opaque(square, icon, cx - left, cy - top, size, opaque, degrees);
        blend_pixmap(pixmap, square, left as i32, top as i32, alpha);
    });
}

fn rasterize_icon_mask(icon: Icon, side: u32, cx: f32, cy: f32, size: f32, degrees: f32) -> IconMask {
    let Some(mut square) = Pixmap::new(side, side) else {
        return IconMask { offset_x: 0, offset_y: 0, width: 0, height: 0, alpha: Vec::new() };
    };
    draw_icon_opaque(&mut square, icon, cx, cy, size, Color::WHITE, degrees);
    let data = square.data();
    let side = side as usize;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (side, side, 0usize, 0usize);
    for y in 0..side {
        let row = y * side;
        for x in 0..side {
            if data[(row + x) * 4 + 3] != 0 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x || min_y > max_y {
        return IconMask { offset_x: 0, offset_y: 0, width: 0, height: 0, alpha: Vec::new() };
    }
    let (width, height) = (max_x - min_x + 1, max_y - min_y + 1);
    let mut alpha = Vec::with_capacity(width * height);
    for y in min_y..=max_y {
        let row = y * side;
        for x in min_x..=max_x {
            alpha.push(data[(row + x) * 4 + 3]);
        }
    }
    IconMask { offset_x: min_x as i32, offset_y: min_y as i32, width, height, alpha }
}

fn blend_icon_mask(pixmap: &mut Pixmap, mask: &IconMask, x: i32, y: i32, color: tiny_skia::PremultipliedColorU8) {
    if mask.width == 0 || mask.height == 0 {
        return;
    }
    let (pw, ph) = (pixmap.width() as i32, pixmap.height() as i32);
    let (left, top, right, bottom) = match active_clip(pixmap) {
        Some(clip) => (clip.x0, clip.y0, clip.x1, clip.y1),
        None => (0, 0, pw, ph),
    };
    let x0 = (left - x).max(0);
    let y0 = (top - y).max(0);
    let x1 = (right - x).min(mask.width as i32);
    let y1 = (bottom - y).min(mask.height as i32);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let source = [color.red() as u32, color.green() as u32, color.blue() as u32, color.alpha() as u32];
    let opaque = [color.red(), color.green(), color.blue(), 255];
    let data = pixmap.data_mut();
    let stride = pw as usize * 4;
    for my in y0..y1 {
        let dst_row = (y + my) as usize * stride;
        let src_row = my as usize * mask.width;
        for mx in x0..x1 {
            let coverage = mask.alpha[src_row + mx as usize] as u32;
            if coverage == 0 {
                continue;
            }
            let at = dst_row + (x + mx) as usize * 4;
            if coverage == 255 && source[3] == 255 {
                data[at..at + 4].copy_from_slice(&opaque);
                continue;
            }
            let src_a = ((source[3] * coverage + 128) * 257) >> 16;
            let keep = 255 - src_a;
            for channel in 0..4 {
                let over = ((source[channel] * coverage + 128) * 257) >> 16;
                data[at + channel] = (over + (((data[at + channel] as u32 * keep + 128) * 257) >> 16)).min(255) as u8;
            }
        }
    }
}

fn draw_icon_opaque(pixmap: &mut Pixmap, icon: Icon, cx: f32, cy: f32, size: f32, color: Color, degrees: f32) {
    let scale = size / 24.0;
    let transform = if degrees == 0.0 {
        Transform::from_row(scale, 0.0, 0.0, scale, cx - size / 2.0, cy - size / 2.0)
    } else {
        Transform::from_translate(-12.0, -12.0).post_scale(scale, scale).post_rotate(degrees).post_translate(cx, cy)
    };
    let paint = solid(color);
    let mask = clip_mask(pixmap);
    with_icon_paths(icon, |fill, stroke| {
        if let Some(path) = fill {
            pixmap.fill_path(path, &paint, FillRule::Winding, transform, mask);
            let soften = Stroke { width: 1.1, line_join: LineJoin::Round, ..Stroke::default() };
            pixmap.stroke_path(path, &paint, &soften, transform, mask);
        }
        if let Some(path) = stroke {
            let stroke = Stroke { width: 1.9, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
            pixmap.stroke_path(path, &paint, &stroke, transform, mask);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_icon_matches_direct_render() {
        forget_icons();
        for (icon, color) in [
            (Icon::Settings, Color::from_rgba8(240, 240, 240, 255)),
            (Icon::Settings, Color::from_rgba8(240, 240, 240, 180)),
            (Icon::Play, Color::from_rgba8(20, 20, 20, 255)),
            (Icon::Volume, Color::from_rgba8(255, 255, 255, 160)),
            (Icon::ChevronDown, Color::from_rgba8(200, 220, 255, 200)),
        ] {
            let mut cached = Pixmap::new(64, 64).unwrap();
            let mut reference = Pixmap::new(64, 64).unwrap();
            cached.fill(Color::from_rgba8(30, 40, 50, 255));
            reference.fill(Color::from_rgba8(30, 40, 50, 255));
            draw_icon(&mut cached, icon, 32.0, 32.0, 20.0, color);
            let side = (20.0f32 * 1.2).ceil() as u32 + 4;
            let left = (32.0 - side as f32 / 2.0).floor();
            let mut scratch = Pixmap::new(side, side).unwrap();
            let mut opaque = color;
            opaque.set_alpha(1.0);
            draw_icon_opaque(&mut scratch, icon, 32.0 - left, 32.0 - left, 20.0, opaque, 0.0);
            blend_pixmap(&mut reference, &scratch, left as i32, left as i32, color.alpha());
            let max_diff = cached.data().iter().zip(reference.data()).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
            let limit = if matches!(icon, Icon::Settings | Icon::Play | Icon::Volume) { 4 } else { 2 };
            assert!(max_diff <= limit, "icon diff {max_diff}");
        }
    }

    #[test]
    fn cached_icon_respects_clip() {
        forget_icons();
        let mut frame = Pixmap::new(64, 64).unwrap();
        frame.fill(Color::from_rgba8(10, 10, 10, 255));
        crate::clip::push_clip(&frame, 32.0, 0.0, 32.0, 64.0);
        draw_icon(&mut frame, Icon::Settings, 32.0, 32.0, 24.0, Color::WHITE);
        crate::clip::pop_clip();
        for y in 0..64usize {
            for x in 0..32usize {
                let at = (y * 64 + x) * 4;
                assert_eq!(&frame.data()[at..at + 4], &[10, 10, 10, 255]);
            }
        }
    }
}
