use crate::BoardRectMm;
use crate::FieldSets;
use crate::Layout;
use crate::SurfaceMm;
use crate::TableEdge;
use smearor_commons_geometry::Millimeters;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::Vec2;
use tangible_objects_model::Field;
use tangible_objects_model::FieldName;
use tangible_objects_model::FieldPolicy;
use tangible_objects_model::FieldSet;
use tangible_objects_model::FieldSetName;
use tangible_objects_model::FrameCount;
use tangible_objects_model::Shape;
use tangibles_chess_geometry::BOARD_GRID;

/// Builds the chess [`FieldSet`] from board geometry in screen
/// millimeters.
///
/// Board fields are absolute screen-mm rectangles; confirm zones,
/// captured-piece trays and parking columns sit just outside the board
/// edges.
pub struct FieldSetBuilder {
    /// Board rectangle in screen millimeters.
    pub board_mm: BoardRectMm,
    /// Overall window (screen) size in millimeters.
    pub window_mm: SurfaceMm,
}

impl FieldSetBuilder {
    /// Creates a builder; `board_mm` is (x, y, side) of the board square
    /// and `window_mm` the full window size in millimeters.
    pub fn new(board_mm: impl Into<BoardRectMm>, window_mm: impl Into<SurfaceMm>) -> Self {
        Self {
            board_mm: board_mm.into(),
            window_mm: window_mm.into(),
        }
    }

    /// One occupancy cell named `name` with absolute bounds.
    fn field(name: impl std::fmt::Display, rect: Rect<Millimeters>) -> Field {
        Field {
            name: FieldName::new(name.to_string()),
            shape: Shape::Rect(rect.into()),
        }
    }

    /// Builds the full field set: 64 board cells + 2 confirm zones +
    /// 2 captured trays + up to 2 parking columns, suppressing marker
    /// contacts from the OS.
    ///
    /// Disjointness is structural: the confirm zone and tray on each
    /// side split the free strip between the board edge and the surface
    /// edge without gaps or clamps that could invert a region. A board
    /// that would poke past the surface is shrunk to fit first, since
    /// any overflow row would overlap the degenerate edge zones.
    pub fn build(&self) -> FieldSet {
        let layout = self.layout();
        let mut fields = self.board_fields(&layout);
        fields.extend(self.edge_fields(TableEdge::South, &layout));
        fields.extend(self.edge_fields(TableEdge::North, &layout));
        fields.extend(self.parking_fields(&layout));
        FieldSet {
            name: FieldSetName::new(crate::FIELD_SET_NAME),
            window: None,
            stability: FrameCount::new(2),
            fields,
            suppress: true,
            enabled: true,
            policy: FieldPolicy::Suppress,
        }
    }

    /// Both sets: the board suppress set plus the fullscreen
    /// passthrough set.
    pub fn build_all(&self) -> FieldSets {
        FieldSets {
            board: self.build(),
            touch: self.touch_set(),
        }
    }

    /// A fullscreen `passthrough` set covering the whole surface.
    ///
    /// Registered alongside [`Self::build`]: the chess fields win the
    /// overlap (suppression has priority over passthrough), while taps
    /// on panels and menus outside the field coverage flow to the app
    /// without the engine's frame-1 withholding
    /// (FIELD_SET_PASSTHROUGH.md). The single `surface` field keeps
    /// occupancy reporting trivially consistent.
    pub fn touch_set(&self) -> FieldSet {
        FieldSet {
            name: FieldSetName::new(crate::TOUCH_SET_NAME),
            window: None,
            stability: FrameCount::new(2),
            fields: vec![Self::field("surface", Rect::new(Vec2::new(0.0, 0.0), self.window_mm.0))],
            suppress: false,
            enabled: true,
            policy: FieldPolicy::Passthrough,
        }
    }

    /// Derived geometry for one build pass: the board clamped into the
    /// surface, the cell size and the confirm-zone depth scaled to it
    /// (half a square fits a resting figure - ~40mm on an 80mm cell -
    /// without eating the whole tray strip).
    fn layout(&self) -> Layout {
        let board = self.board_mm.origin();
        let side = self
            .board_mm
            .side()
            .min(self.window_mm.width() - board.x_unit())
            .min(self.window_mm.height() - board.y_unit())
            .max(Millimeters::default());
        let cell = side * 0.125;
        Layout {
            board,
            side,
            cell,
            gap: Millimeters::new(4.0),
            zone: cell * 0.5,
            surface: self.window_mm,
        }
    }

    /// The 64 board cells `f0`..`f63`, row-major from the board's
    /// top-left corner.
    fn board_fields(&self, layout: &Layout) -> Vec<Field> {
        let frame = Rect::new(layout.board, Vec2::splat(layout.side));
        (0..64)
            .filter_map(|index| {
                let cell = BOARD_GRID.cell(index)?;
                Some(Self::field(format!("f{index}"), BOARD_GRID.rect_within(cell, frame)))
            })
            .collect()
    }

    /// Confirm strip + captured tray on one board edge. The confirm
    /// zone sits directly at the board edge and takes `zone` depth of
    /// the free strip; the tray claims the rest to the surface edge -
    /// collapsing to a zero-height region when no room is left (a
    /// zero-height region never overlaps).
    fn edge_fields(&self, edge: TableEdge, layout: &Layout) -> Vec<Field> {
        let (btn, tray, y0, y1, ty0, ty1) = match edge {
            TableEdge::South => {
                let top = layout.board.y_unit() + layout.side + layout.gap;
                let confirm_h = (layout.surface.height() - top).max(Millimeters::default()).min(layout.zone);
                (
                    crate::Zone::BtnSouth,
                    crate::Zone::TraySouth,
                    top,
                    top + confirm_h,
                    (top + confirm_h).min(layout.surface.height()),
                    layout.surface.height(),
                )
            }
            TableEdge::North => {
                let bottom = (layout.board.y_unit() - layout.gap).max(Millimeters::default());
                let confirm_h = bottom.min(layout.zone);
                (
                    crate::Zone::BtnNorth,
                    crate::Zone::TrayNorth,
                    bottom - confirm_h,
                    bottom,
                    Millimeters::default(),
                    bottom - confirm_h,
                )
            }
            // East/West host the parking strips, not confirm/tray zones.
            TableEdge::East | TableEdge::West => return Vec::new(),
        };
        vec![
            Self::field(
                btn,
                rect_mm(
                    Vec2::from_mm(layout.board.x_unit() + layout.side * 0.35, y0),
                    Vec2::from_mm(layout.board.x_unit() + layout.side * 0.65, y1),
                ),
            ),
            Self::field(
                tray,
                rect_mm(Vec2::from_mm(layout.board.x_unit(), ty0), Vec2::from_mm(layout.board.x_unit() + layout.side, ty1)),
            ),
        ]
    }

    /// Captured-piece parking cells beside the board - one board cell
    /// wide, eight cells tall. Each side registers only where a full
    /// column actually fits between board and surface edge; the cells
    /// are individual fields so the app knows exactly which cell a
    /// parked marker rests on.
    fn parking_fields(&self, layout: &Layout) -> Vec<Field> {
        let mut fields = Vec::new();
        for row in 0..crate::CapSide::ROWS {
            let y0 = layout.board.y_unit() + layout.cell * f64::from(row);
            // Shared boundaries must be computed by the same
            // expression as the neighbour's edge - `y0 + cell` rounds
            // differently than `by + cell * (row + 1)` in f64 and can
            // leave a sub-ULP overlap the daemon's disjointness check
            // rejects.
            let y1 = layout.board.y_unit() + layout.cell * f64::from(row + 1);
            if layout.board.x_unit() >= layout.cell {
                fields.push(Self::field(
                    crate::Zone::Cap {
                        side: crate::CapSide::West,
                        row,
                    },
                    rect_mm(Vec2::from_mm(layout.board.x_unit() - layout.cell, y0), Vec2::from_mm(layout.board.x_unit(), y1)),
                ));
            }
            if layout.board.x_unit() + layout.side + layout.cell <= layout.surface.width() {
                fields.push(Self::field(
                    crate::Zone::Cap {
                        side: crate::CapSide::East,
                        row,
                    },
                    rect_mm(
                        Vec2::from_mm(layout.board.x_unit() + layout.side, y0),
                        Vec2::from_mm(layout.board.x_unit() + layout.side + layout.cell, y1),
                    ),
                ));
            }
        }
        fields
    }
}

/// A rectangle in screen mm from its corner coordinates.
fn rect_mm(min: Vec2<Millimeters>, max: Vec2<Millimeters>) -> Rect<Millimeters> {
    Rect::new(min, max - min)
}

#[cfg(test)]
mod tests {
    use super::FieldSetBuilder;
    use tangible_objects_model::Field;
    use tangible_objects_model::FieldPolicy;
    use tangible_objects_model::Region;

    /// The bounding region of a field's shape - every field built
    /// here is a rect, so the bounds are the shape itself.
    fn bounds(field: &Field) -> Region {
        field.shape.bounding_region()
    }

    #[test]
    fn builds_70_fields_with_board_cells_and_parking() {
        // 800x800mm window, 640mm board centered.
        let set = FieldSetBuilder::new((80.0, 80.0, 640.0), (800.0, 800.0)).build();
        assert_eq!(set.name.as_str(), "chess");
        assert!(set.suppress);
        assert!(set.is_disjoint());
        assert_eq!(set.fields.len(), 84);
        let f0 = set.fields.iter().find(|f| f.name.as_str() == "f0").expect("f0");
        assert_eq!(bounds(f0).x_min.as_f64(), 80.0);
        assert_eq!(bounds(f0).y_min.as_f64(), 80.0);
        let f63 = set.fields.iter().find(|f| f.name.as_str() == "f63").expect("f63");
        assert_eq!(bounds(f63).x_max.as_f64(), 720.0);
        assert_eq!(bounds(f63).y_max.as_f64(), 720.0);
        for name in ["btn-south", "btn-north", "tray-south", "tray-north"] {
            assert!(set.fields.iter().any(|f| f.name.as_str() == name), "missing {name}");
        }
        for row in 0..8 {
            for side in ["cap-west", "cap-east"] {
                let name = format!("{side}-{row}");
                assert!(set.fields.iter().any(|f| f.name.as_str() == name), "missing {name}");
            }
        }
        let west3 = set.fields.iter().find(|f| f.name.as_str() == "cap-west-3").expect("cap-west-3");
        assert_eq!(bounds(west3).x_min.as_f64(), 0.0);
        assert_eq!(bounds(west3).x_max.as_f64(), 80.0);
        assert_eq!(bounds(west3).y_min.as_f64(), 320.0);
        assert_eq!(bounds(west3).y_max.as_f64(), 400.0);
    }

    #[test]
    fn parking_columns_only_when_the_margin_fits() {
        // A board flush with the surface's left edge has no west strip
        // but still gets an east one.
        let set = FieldSetBuilder::new((0.0, 80.0, 640.0), (800.0, 800.0)).build();
        assert!(set.is_disjoint());
        assert!(set.fields.iter().all(|f| !f.name.as_str().starts_with("cap-west")));
        assert_eq!(set.fields.iter().filter(|f| f.name.as_str().starts_with("cap-east")).count(), 8);
        // Less than one board cell of margin fits neither side.
        let set = FieldSetBuilder::new((10.0, 80.0, 640.0), (700.0, 800.0)).build();
        assert!(set.fields.iter().all(|f| !f.name.as_str().starts_with("cap-")));
    }

    #[test]
    fn tight_window_collapses_zones_without_overlap() {
        // The board fills the window edge to edge - the south zones
        // collapse but the set must stay disjoint (the daemon rejects
        // overlapping fields at registration).
        let set = FieldSetBuilder::new((0.0, 0.0, 800.0), (800.0, 800.0)).build();
        assert!(set.is_disjoint());
        let tray = set.fields.iter().find(|f| f.name.as_str() == "tray-south").expect("tray");
        assert_eq!(bounds(tray).y_min.as_f64(), 800.0);
        assert_eq!(bounds(tray).y_max.as_f64(), 800.0);
    }

    #[test]
    fn parking_cells_share_exact_boundaries() {
        // The daemon rejects overlapping fields: neighbouring cap
        // cells must share a bitwise-equal boundary, not two
        // independently rounded edges that drift a sub-ULP apart.
        let set = FieldSetBuilder::new((40.5, 30.5, 481.7), (600.0, 600.0)).build();
        assert!(set.is_disjoint());
        let west: Vec<_> = set.fields.iter().filter(|f| f.name.as_str().starts_with("cap-west")).collect();
        for pair in west.windows(2) {
            assert_eq!(bounds(pair[0]).y_max.as_f64(), bounds(pair[1]).y_min.as_f64(), "{} vs {}", pair[0].name, pair[1].name);
        }
    }

    #[test]
    fn touch_set_covers_the_surface_as_passthrough() {
        // The fullscreen passthrough set: one `surface` field, no
        // suppression - taps flow to the app while the chess fields
        // keep suppressing their overlapping area.
        let set = FieldSetBuilder::new((80.0, 80.0, 640.0), (800.0, 700.0)).touch_set();
        assert_eq!(set.name.as_str(), "chess-touch");
        assert_eq!(set.policy, FieldPolicy::Passthrough);
        assert!(!set.suppress);
        assert!(set.is_disjoint());
        assert_eq!(set.fields.len(), 1);
        let surface = bounds(&set.fields[0]);
        assert_eq!(surface.x_min.as_f64(), 0.0);
        assert_eq!(surface.y_min.as_f64(), 0.0);
        assert_eq!(surface.x_max.as_f64(), 800.0);
        assert_eq!(surface.y_max.as_f64(), 700.0);
    }

    #[test]
    fn oversized_board_is_clamped_into_the_surface() {
        // A board taller than the window would overlap the collapsed
        // tray line - the builder shrinks it to fit.
        let set = FieldSetBuilder::new((10.0, 5.0, 900.0), (800.0, 400.0)).build();
        assert!(set.is_disjoint());
        let f63 = set.fields.iter().find(|f| f.name.as_str() == "f63").expect("f63");
        assert!(bounds(f63).y_max.as_f64() <= 400.0);
    }
}
