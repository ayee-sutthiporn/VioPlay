//! The song list pulled out of the player into a window of its own: which side of the player it snaps to when dropped
//! near, and where it then stands. All in screen pixels.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// Below the player, inside its window: where the list begins.
    #[default]
    Inside,
    Left,
    Right,
    /// A window of its own, attached to nothing.
    Free,
}

impl Side {
    /// The list has a window of its own.
    pub fn apart(self) -> bool {
        self != Side::Inside
    }
}

/// The side a list dropped at `list` snaps to, when one of its edges is within `near` of the player's.
pub fn snap(player: Rect, list: Rect, near: i32) -> Side {
    let (right, bottom) = (player.x + player.width, player.y + player.height);
    let along_side = list.y < bottom && list.y + list.height > player.y;
    // to go back inside, at least half of the narrower one has to be under the other
    let overlap = (list.x + list.width).min(right) - list.x.max(player.x);
    let along_foot = overlap * 2 >= list.width.min(player.width);
    [
        (Side::Inside, (list.y - bottom).abs(), along_foot),
        (Side::Left, (list.x + list.width - player.x).abs(), along_side),
        (Side::Right, (list.x - right).abs(), along_side),
    ]
    .into_iter()
    .filter(|&(_, gap, along)| along && gap <= near)
    .min_by_key(|&(_, gap, _)| gap)
    .map_or(Side::Free, |(side, _, _)| side)
}

/// Where a list of this size stands beside the player; None for one that does not stand beside it.
pub fn beside(player: Rect, side: Side, width: i32, height: i32) -> Option<Rect> {
    let x = match side {
        Side::Left => player.x - width,
        Side::Right => player.x + player.width,
        Side::Inside | Side::Free => return None,
    };
    Some(Rect { x, y: player.y, width, height })
}

/// The same window moved, and made smaller if need be, so that it lies wholly on the screen.
pub fn onto(screen: Rect, window: Rect) -> Rect {
    let (width, height) = (window.width.min(screen.width), window.height.min(screen.height));
    Rect {
        x: window.x.clamp(screen.x, screen.x + screen.width - width),
        y: window.y.clamp(screen.y, screen.y + screen.height - height),
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYER: Rect = Rect { x: 500, y: 100, width: 420, height: 300 };

    fn list(x: i32, y: i32) -> Rect {
        Rect { x, y, width: 400, height: 500 }
    }

    #[test]
    fn snaps_to_the_side_it_is_dropped_near() {
        assert_eq!(snap(PLAYER, list(110, 150), 24), Side::Left); // its right edge 10 short of the player
        assert_eq!(snap(PLAYER, list(905, 90), 24), Side::Right); // 15 inside the player's right edge
        assert_eq!(snap(PLAYER, list(520, 410), 24), Side::Inside); // just under the player
    }

    #[test]
    fn stays_free_away_from_the_edges() {
        assert_eq!(snap(PLAYER, list(1000, 100), 24), Side::Free);
        assert_eq!(snap(PLAYER, list(500, 500), 24), Side::Free);
        // level with an edge but nowhere along it
        assert_eq!(snap(PLAYER, list(920, 700), 24), Side::Free);
        assert_eq!(snap(PLAYER, list(1200, 400), 24), Side::Free);
        // pulled off sideways: under the player by less than half
        assert_eq!(snap(PLAYER, list(800, 400), 24), Side::Free);
    }

    #[test]
    fn stands_beside_the_player_with_the_tops_level() {
        assert_eq!(beside(PLAYER, Side::Left, 400, 500), Some(Rect { x: 100, y: 100, width: 400, height: 500 }));
        assert_eq!(beside(PLAYER, Side::Right, 400, 500), Some(Rect { x: 920, y: 100, width: 400, height: 500 }));
        assert_eq!(beside(PLAYER, Side::Free, 400, 500), None);
        assert_eq!(beside(PLAYER, Side::Inside, 400, 500), None);
    }

    #[test]
    fn comes_back_onto_the_screen_after_a_screen_is_gone() {
        let screen = Rect { x: 0, y: 0, width: 1920, height: 1040 };
        assert_eq!(onto(screen, list(3000, -50)), Rect { x: 1520, y: 0, width: 400, height: 500 });
        assert_eq!(onto(screen, Rect { x: 10, y: 10, width: 4000, height: 2000 }), screen);
        assert_eq!(onto(screen, list(100, 100)), list(100, 100));
    }
}
