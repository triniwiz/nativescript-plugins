use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Vertical,
    Horizontal,
}

/// Page placement at zoom 1, in points. Pages are stacked along the main axis and centered on
/// the cross axis.
#[derive(Debug, Clone)]
pub struct Layout {
    sizes: Vec<[f32; 2]>,
    starts: Vec<f32>,
    direction: Direction,
    padding: f32,
    cross: f32,
    extent: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new(Vec::new(), Direction::Vertical, 0., 0.)
    }
}

impl Layout {
    pub fn new(sizes: Vec<[f32; 2]>, direction: Direction, spacing: f32, padding: f32) -> Self {
        let (main, cross) = match direction {
            Direction::Vertical => (1, 0),
            Direction::Horizontal => (0, 1),
        };
        let mut starts = Vec::with_capacity(sizes.len());
        let mut cursor = padding;
        let mut max_cross = 0f32;
        for (i, size) in sizes.iter().enumerate() {
            if i > 0 {
                cursor += spacing;
            }
            starts.push(cursor);
            cursor += size[main];
            max_cross = max_cross.max(size[cross]);
        }
        Self { sizes, starts, direction, padding, cross: max_cross, extent: cursor + padding }
    }

    pub fn len(&self) -> usize {
        self.sizes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sizes.is_empty()
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }

    pub fn page_size(&self, index: usize) -> [f32; 2] {
        self.sizes[index]
    }

    pub fn max_page_size(&self) -> [f32; 2] {
        self.sizes.iter().fold([0f32; 2], |m, s| [m[0].max(s[0]), m[1].max(s[1])])
    }

    /// Content size at zoom 1, padding included.
    pub fn content_size(&self) -> [f32; 2] {
        let cross = self.cross + self.padding * 2.;
        match self.direction {
            Direction::Vertical => [cross, self.extent],
            Direction::Horizontal => [self.extent, cross],
        }
    }

    /// [x, y, width, height] at zoom 1.
    pub fn page_rect(&self, index: usize) -> [f32; 4] {
        let [w, h] = self.sizes[index];
        let start = self.starts[index];
        match self.direction {
            Direction::Vertical => [self.padding + (self.cross - w) / 2., start, w, h],
            Direction::Horizontal => [start, self.padding + (self.cross - h) / 2., w, h],
        }
    }

    fn main_size(&self, index: usize) -> f32 {
        match self.direction {
            Direction::Vertical => self.sizes[index][1],
            Direction::Horizontal => self.sizes[index][0],
        }
    }

    /// Pages intersecting the main-axis interval `[from, to)` (zoom 1).
    pub fn range(&self, from: f32, to: f32) -> Range<usize> {
        if self.sizes.is_empty() || to <= from {
            return 0..0;
        }
        let first = self.starts.partition_point(|&s| s <= from).saturating_sub(1);
        let first = if self.starts[first] + self.main_size(first) <= from { first + 1 } else { first };
        let end = self.starts.partition_point(|&s| s < to);
        first.min(end)..end
    }

    /// The page at a main-axis position, or the nearest one.
    pub fn page_at(&self, position: f32) -> usize {
        if self.sizes.is_empty() {
            return 0;
        }
        let i = self.starts.partition_point(|&s| s <= position).saturating_sub(1);
        if i + 1 < self.starts.len() {
            let gap_mid = (self.starts[i] + self.main_size(i) + self.starts[i + 1]) / 2.;
            if position > gap_mid {
                return i + 1;
            }
        }
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        let l = Layout::new(vec![[100., 200.], [50., 100.], [100., 200.]], Direction::Vertical, 10., 5.);
        assert_eq!(l.content_size(), [110., 5. + 200. + 10. + 100. + 10. + 200. + 5.]);
        assert_eq!(l.page_rect(1), [5. + 25., 215., 50., 100.]);
        assert_eq!(l.range(0., 1.), 0..0);
        assert_eq!(l.range(0., 6.), 0..1);
        assert_eq!(l.range(205., 214.), 1..1);
        assert_eq!(l.range(204., 216.), 0..2);
        assert_eq!(l.range(300., 1000.), 1..3);
        assert_eq!(l.page_at(0.), 0);
        assert_eq!(l.page_at(212.), 1);
        assert_eq!(l.page_at(1000.), 2);
    }
}
