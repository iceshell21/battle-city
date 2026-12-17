//! Terrain layers of the battlefield.

use crate::constants::{
    BLOCK_SIZE, BRICK_SIZE, FOREST_SIZE, N_BRICK, N_FOREST, N_RIVER, N_SNOW, N_STEEL, RIVER_SIZE,
    SNOW_SIZE, STEEL_SIZE,
};
use crate::physics::geometry::test_collide;
use crate::physics::movement::CollisionSource;
use crate::physics::rect::Rect;
use crate::types::Point;

/// What the shovel power-up converts the eagle walls into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShovelTarget {
    /// Turn the walls into steel.
    Steel,
    /// Turn the walls back into brick.
    Brick,
}

/// Layered terrain of one battlefield.
///
/// Five flat boolean grids indexed by `row * n + col` (brick 52x52, steel
/// 26x26, river, snow and forest 13x13), the eagle position and a version
/// counter bumped on every mutation.
#[derive(Debug, Clone)]
pub struct TerrainMap {
    bricks: Vec<bool>,
    steels: Vec<bool>,
    rivers: Vec<bool>,
    snows: Vec<bool>,
    forests: Vec<bool>,
    eagle: Option<Point>,
    eagle_broken: bool,
    version: u32,
}

impl Default for TerrainMap {
    fn default() -> Self {
        Self::new()
    }
}

impl TerrainMap {
    /// Creates an empty terrain without an eagle.
    pub fn new() -> Self {
        tracing::debug!("creating empty terrain");
        Self {
            bricks: vec![false; N_BRICK * N_BRICK],
            steels: vec![false; N_STEEL * N_STEEL],
            rivers: vec![false; N_RIVER * N_RIVER],
            snows: vec![false; N_SNOW * N_SNOW],
            forests: vec![false; N_FOREST * N_FOREST],
            eagle: None,
            eagle_broken: false,
            version: 0,
        }
    }

    /// Eagle position, if the stage has one.
    pub fn eagle(&self) -> Option<Point> {
        self.eagle
    }

    /// Sets or clears the eagle position.
    pub fn set_eagle(&mut self, eagle: Option<Point>) {
        self.eagle = eagle;
    }

    /// Whether the eagle was destroyed.
    pub fn eagle_broken(&self) -> bool {
        self.eagle_broken
    }

    /// Terrain version, bumped on every mutation.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Marks the eagle as destroyed.
    pub fn destroy_eagle(&mut self) {
        self.eagle_broken = true;
        tracing::debug!("eagle destroyed");
    }

    pub(crate) fn set_brick(&mut self, row: usize, col: usize, value: bool) {
        self.bricks[row * N_BRICK + col] = value;
    }

    pub(crate) fn set_steel(&mut self, row: usize, col: usize, value: bool) {
        self.steels[row * N_STEEL + col] = value;
    }

    pub(crate) fn set_river(&mut self, row: usize, col: usize, value: bool) {
        self.rivers[row * N_RIVER + col] = value;
    }

    pub(crate) fn set_snow(&mut self, row: usize, col: usize, value: bool) {
        self.snows[row * N_SNOW + col] = value;
    }

    pub(crate) fn set_forest(&mut self, row: usize, col: usize, value: bool) {
        self.forests[row * N_FOREST + col] = value;
    }

    #[cfg(test)]
    pub(crate) fn brick_at(&self, row: usize, col: usize) -> bool {
        self.bricks[row * N_BRICK + col]
    }

    #[cfg(test)]
    pub(crate) fn steel_at(&self, row: usize, col: usize) -> bool {
        self.steels[row * N_STEEL + col]
    }

    #[cfg(test)]
    pub(crate) fn river_at(&self, row: usize, col: usize) -> bool {
        self.rivers[row * N_RIVER + col]
    }

    /// Calls `f(x, y, index)` for every brick sub-cell in ascending index order.
    pub fn for_each_brick(&self, f: impl FnMut(f64, f64, usize)) {
        for_each_cell(&self.bricks, N_BRICK, BRICK_SIZE, f);
    }

    /// Calls `f(x, y, index)` for every steel sub-cell in ascending index order.
    pub fn for_each_steel(&self, f: impl FnMut(f64, f64, usize)) {
        for_each_cell(&self.steels, N_STEEL, STEEL_SIZE, f);
    }

    /// Calls `f(x, y, index)` for every river cell in ascending index order.
    pub fn for_each_river(&self, f: impl FnMut(f64, f64, usize)) {
        for_each_cell(&self.rivers, N_RIVER, RIVER_SIZE, f);
    }

    /// Calls `f(x, y, index)` for every snow cell in ascending index order.
    pub fn for_each_snow(&self, f: impl FnMut(f64, f64, usize)) {
        for_each_cell(&self.snows, N_SNOW, SNOW_SIZE, f);
    }

    /// Calls `f(x, y, index)` for every forest cell in ascending index order.
    pub fn for_each_forest(&self, f: impl FnMut(f64, f64, usize)) {
        for_each_cell(&self.forests, N_FOREST, FOREST_SIZE, f);
    }

    /// Whether the pixel lies on snow; out-of-range coordinates are false.
    pub fn is_snow_at(&self, px: f64, py: f64) -> bool {
        let col = (px / SNOW_SIZE).floor();
        let row = (py / SNOW_SIZE).floor();
        if col < 0.0 || row < 0.0 || col >= N_SNOW as f64 || row >= N_SNOW as f64 {
            return false;
        }
        self.snows[row as usize * N_SNOW + col as usize]
    }

    /// Whether the rectangle overlaps any brick sub-cell.
    pub fn collide_brick(&self, rect: Rect, threshold: f64) -> bool {
        collide_cells(&self.bricks, N_BRICK, BRICK_SIZE, rect, threshold)
    }

    /// Whether the rectangle overlaps any steel sub-cell.
    pub fn collide_steel(&self, rect: Rect, threshold: f64) -> bool {
        collide_cells(&self.steels, N_STEEL, STEEL_SIZE, rect, threshold)
    }

    /// Whether the rectangle overlaps any river cell.
    pub fn collide_river(&self, rect: Rect, threshold: f64) -> bool {
        collide_cells(&self.rivers, N_RIVER, RIVER_SIZE, rect, threshold)
    }

    /// Brick sub-cell indices in the rectangle range, boundary inclusive.
    pub fn brick_indices_in(&self, rect: Rect) -> Vec<usize> {
        collect_indices(&self.bricks, N_BRICK, BRICK_SIZE, rect)
    }

    /// Steel sub-cell indices in the rectangle range, boundary inclusive.
    pub fn steel_indices_in(&self, rect: Rect) -> Vec<usize> {
        collect_indices(&self.steels, N_STEEL, STEEL_SIZE, rect)
    }

    /// Pixel rectangle of a brick sub-cell index.
    pub fn brick_rect_at(index: usize) -> Rect {
        Rect::new(
            (index % N_BRICK) as f64 * BRICK_SIZE,
            (index / N_BRICK) as f64 * BRICK_SIZE,
            BRICK_SIZE,
            BRICK_SIZE,
        )
    }

    /// Pixel rectangle of a steel sub-cell index.
    pub fn steel_rect_at(index: usize) -> Rect {
        Rect::new(
            (index % N_STEEL) as f64 * STEEL_SIZE,
            (index / N_STEEL) as f64 * STEEL_SIZE,
            STEEL_SIZE,
            STEEL_SIZE,
        )
    }

    /// Every index in the rectangle range, lit or not, ascending row-major.
    pub fn range_indices(n: usize, size: f64, rect: Rect) -> Vec<usize> {
        let Some((col1, col2)) = index_range(n, size, rect.x, rect.width) else {
            return Vec::new();
        };
        let Some((row1, row2)) = index_range(n, size, rect.y, rect.height) else {
            return Vec::new();
        };
        let mut indices = Vec::new();
        for row in row1..=row2 {
            for col in col1..=col2 {
                indices.push(row * n + col);
            }
        }
        indices
    }

    /// Clears the given brick sub-cells; bumps the version once if anything changed.
    pub fn remove_bricks(&mut self, indices: &[usize]) {
        if remove_cells(&mut self.bricks, indices) {
            self.version += 1;
        }
    }

    /// Clears the given steel sub-cells; bumps the version once if anything changed.
    pub fn remove_steels(&mut self, indices: &[usize]) {
        if remove_cells(&mut self.steels, indices) {
            self.version += 1;
        }
    }

    /// Converts the eagle walls to steel or brick, skipping excluded rects.
    pub fn shovel_convert(&mut self, target: ShovelTarget, excludes: &[Rect]) {
        let Some(eagle) = self.eagle else {
            return;
        };
        let area = Rect::new(eagle.x - 8.0, eagle.y - 8.0, 31.0, 31.0);
        match target {
            ShovelTarget::Steel => {
                for index in Self::range_indices(N_STEEL, STEEL_SIZE, area) {
                    let cell = Self::steel_rect_at(index);
                    if !excludes.iter().any(|e| test_collide(*e, cell, -0.1)) {
                        self.steels[index] = true;
                    }
                }
                for index in Self::range_indices(N_BRICK, BRICK_SIZE, area) {
                    self.bricks[index] = false;
                }
            }
            ShovelTarget::Brick => {
                for index in Self::range_indices(N_BRICK, BRICK_SIZE, area) {
                    let cell = Self::brick_rect_at(index);
                    if !excludes.iter().any(|e| test_collide(*e, cell, -0.1)) {
                        self.bricks[index] = true;
                    }
                }
                for index in Self::range_indices(N_STEEL, STEEL_SIZE, area) {
                    self.steels[index] = false;
                }
            }
        }
        self.version += 1;
        tracing::debug!(?target, "shovel conversion applied");
    }
}

impl CollisionSource for TerrainMap {
    fn eagle_rect(&self) -> Option<Rect> {
        self.eagle
            .map(|eagle| Rect::new(eagle.x, eagle.y, BLOCK_SIZE, BLOCK_SIZE))
    }

    fn collides_brick(&self, rect: Rect, threshold: f64) -> bool {
        self.collide_brick(rect, threshold)
    }

    fn collides_steel(&self, rect: Rect, threshold: f64) -> bool {
        self.collide_steel(rect, threshold)
    }

    fn collides_river(&self, rect: Rect, threshold: f64) -> bool {
        self.collide_river(rect, threshold)
    }

    fn is_snow_at(&self, x: f64, y: f64) -> bool {
        TerrainMap::is_snow_at(self, x, y)
    }
}

fn for_each_cell(cells: &[bool], n: usize, size: f64, mut f: impl FnMut(f64, f64, usize)) {
    for (index, lit) in cells.iter().enumerate() {
        if *lit {
            let row = index / n;
            let col = index % n;
            f(col as f64 * size, row as f64 * size, index);
        }
    }
}

fn index_range(n: usize, size: f64, start: f64, extent: f64) -> Option<(usize, usize)> {
    let first = (start / size).floor().max(0.0);
    let last = ((start + extent) / size).floor().min((n - 1) as f64);
    if last < first {
        return None;
    }
    Some((first as usize, last as usize))
}

fn collide_cells(cells: &[bool], n: usize, size: f64, rect: Rect, threshold: f64) -> bool {
    let Some((col1, col2)) = index_range(n, size, rect.x, rect.width) else {
        return false;
    };
    let Some((row1, row2)) = index_range(n, size, rect.y, rect.height) else {
        return false;
    };
    for row in row1..=row2 {
        for col in col1..=col2 {
            if cells[row * n + col] {
                let cell = Rect::new(col as f64 * size, row as f64 * size, size, size);
                if test_collide(cell, rect, threshold) {
                    return true;
                }
            }
        }
    }
    false
}

fn collect_indices(cells: &[bool], n: usize, size: f64, rect: Rect) -> Vec<usize> {
    let Some((col1, col2)) = index_range(n, size, rect.x, rect.width) else {
        return Vec::new();
    };
    let Some((row1, row2)) = index_range(n, size, rect.y, rect.height) else {
        return Vec::new();
    };
    let mut indices = Vec::new();
    for row in row1..=row2 {
        for col in col1..=col2 {
            let index = row * n + col;
            if cells[index] {
                indices.push(index);
            }
        }
    }
    indices
}

fn remove_cells(cells: &mut [bool], indices: &[usize]) -> bool {
    let mut changed = false;
    for &index in indices {
        if index < cells.len() && cells[index] {
            cells[index] = false;
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_collides_with_brick_subcell() {
        let mut map = TerrainMap::new();
        map.set_brick(0, 0, true);
        assert!(map.collide_brick(Rect::new(0.0, 0.0, 16.0, 16.0), 0.0));
        assert!(!map.collide_brick(Rect::new(4.0, 0.0, 16.0, 16.0), -0.01));
    }

    #[test]
    fn test_collects_boundary_inclusive_indices() {
        let mut map = TerrainMap::new();
        map.set_brick(0, 1, true);
        let indices = map.brick_indices_in(Rect::new(0.0, 0.0, 4.0, 4.0));
        assert_eq!(indices, vec![1]);
        let touching = map.brick_indices_in(Rect::new(0.5, 0.0, 3.5, 4.0));
        assert_eq!(touching, vec![1]);
    }

    #[test]
    fn test_removes_bricks_and_bumps_version_once() {
        let mut map = TerrainMap::new();
        map.set_brick(0, 0, true);
        map.set_brick(0, 1, true);
        map.remove_bricks(&[0, 1, 1]);
        assert_eq!(map.version(), 1);
        assert!(!map.brick_at(0, 0));
        map.remove_bricks(&[0]);
        assert_eq!(map.version(), 1);
    }

    #[test]
    fn test_looks_up_snow_by_pixel() {
        let mut map = TerrainMap::new();
        map.set_snow(1, 2, true);
        assert!(map.is_snow_at(32.0, 16.0));
        assert!(!map.is_snow_at(16.0, 16.0));
        assert!(!map.is_snow_at(-1.0, 16.0));
        assert!(!map.is_snow_at(32.0, 208.0));
    }

    #[test]
    fn test_shovel_converts_eagle_walls() {
        let mut map = TerrainMap::new();
        map.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
        map.shovel_convert(ShovelTarget::Steel, &[]);
        assert!(map.steel_at(24, 12));
        assert_eq!(map.version(), 1);
        map.shovel_convert(ShovelTarget::Brick, &[]);
        assert!(!map.steel_at(24, 12));
        assert!(map.brick_at(48, 24));
        assert_eq!(map.version(), 2);
    }

    #[test]
    fn test_shovel_skips_excluded_cells() {
        let mut map = TerrainMap::new();
        map.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
        let exclude = Rect::new(88.0, 184.0, 31.0, 31.0);
        map.shovel_convert(ShovelTarget::Steel, &[exclude]);
        assert!(!map.steel_at(24, 12));
    }

    #[test]
    fn test_eagle_bounds_tank() {
        let mut map = TerrainMap::new();
        map.set_eagle(Some(Point { x: 64.0, y: 64.0 }));
        assert_eq!(map.eagle_rect(), Some(Rect::new(64.0, 64.0, 16.0, 16.0)));
        map.destroy_eagle();
        assert!(map.eagle_broken());
        assert_eq!(map.eagle_rect(), Some(Rect::new(64.0, 64.0, 16.0, 16.0)));
    }
}
