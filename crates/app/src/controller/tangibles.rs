//! Tangible backend lifecycle and field-event handling.

use gdk4::prelude::DisplayExt;
use gdk4::prelude::MonitorExt;
use gdk4::prelude::SurfaceExt;
use glib::ControlFlow;
use glib::MainContext;
use gtk4::prelude::NativeExt;
use gtk4::prelude::WidgetExt;
use shakmaty::Position;
use shakmaty::Square;
use smearor_commons_geometry::Millimeters;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::PixelsPerMm;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::Rectangle;
use smearor_commons_geometry::Vec2;
use smearor_commons_geometry::WidgetSizeExt;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use tangible_objects_model::ContactCount;
use tangible_objects_model::TouchPoint;
use tangibles_chess_config::TangibleMode;
use tangibles_chess_material::Side;
use tangibles_chess_moves::GamePhase;
use tangibles_chess_tangibles::BoardRectMm;
use tangibles_chess_tangibles::CapSide;
use tangibles_chess_tangibles::DaemonError;
use tangibles_chess_tangibles::FieldEvent;
use tangibles_chess_tangibles::FieldEventKind;
use tangibles_chess_tangibles::FieldName;
use tangibles_chess_tangibles::FieldSetBuilder;
use tangibles_chess_tangibles::FieldSets;
use tangibles_chess_tangibles::GraphQlSource;
use tangibles_chess_tangibles::InferenceOutput;
use tangibles_chess_tangibles::MockSource;
use tangibles_chess_tangibles::PlacementStatus;
use tangibles_chess_tangibles::SurfaceMm;
use tangibles_chess_tangibles::TableEdge;
use tangibles_chess_tangibles::TangibleSource;
use tangibles_chess_tangibles::ZoneAction;
use tracing::info;
use tracing::warn;

use super::game_controller::GameController;
use super::registry::with_controller;
use super::source::Source;
use crate::placement_issue::PlacementIssue;
use crate::playable::Playable;
use crate::tangible_host::TangibleHost;
use crate::ui::chess_scene::BOARD_FILL;

impl GameController {
    /// Connects to the daemon, registers the chess field set and starts
    /// the event pump (all off the main thread; results hop back via
    /// `idle_add`).
    pub(super) fn activate_tangibles(controller: Rc<RefCell<Self>>) {
        let url = controller.borrow().settings.daemon_url.clone();
        if controller.borrow().host.is_none() {
            match TangibleHost::new() {
                Ok(host) => controller.borrow_mut().host = Some(host),
                Err(err) => {
                    warn!("no tokio runtime: {err}");
                    return;
                }
            }
        }
        // The connect + registration happen on the runtime but are
        // blocking calls; run them on a side thread to keep GTK fluid.
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let host = TangibleHost::new();
            let result = host.ok().and_then(|host| host.connect(&url).ok().map(|s| (host, s)));
            let _ = tx.try_send(result);
        });
        let controller_weak = Rc::downgrade(&controller);
        MainContext::default().spawn_local(async move {
            let Ok(result) = rx.recv().await else {
                return;
            };
            let Some(controller) = controller_weak.upgrade() else {
                return;
            };
            match result {
                Some((host, source)) => {
                    controller.borrow_mut().host = Some(host);
                    Self::start_event_pump(controller.clone(), source.events());
                    controller.borrow_mut().source = Some(Source::Daemon(Rc::new(source)));
                    controller.borrow_mut().sync_scene();
                    info!("tangible daemon connected");
                    Self::register_when_ready(controller.clone());
                }
                None => {
                    controller.borrow().screen.daemon_banner.set_revealed(true);
                    warn!("daemon connection failed");
                }
            }
        });
    }

    /// Registers the chess field set once the scene has a real
    /// allocation - before that, `board_rect_mm` has nothing to scale
    /// and would register a degenerate board. Polls a few times, then
    /// logs and gives up.
    pub(crate) fn register_when_ready(controller: Rc<RefCell<Self>>) {
        let mut tries = 0u8;
        glib::timeout_add_local(Duration::from_millis(100), move || {
            tries += 1;
            // `board_rect()` answers `Some` even at a 1px allocation -
            // require a real size so the registered fields cover real
            // screen area.
            let ready = controller.borrow().screen.surface.scene.width() >= 100;
            if !ready {
                return if tries < 50 {
                    ControlFlow::Continue
                } else {
                    warn!("field set registration skipped: scene never realized");
                    ControlFlow::Break
                };
            }
            let mut controller_ref = controller.borrow_mut();
            let Some(Source::Daemon(source)) = &controller_ref.source else {
                return ControlFlow::Break;
            };
            let source = source.clone();
            let sets = controller_ref.build_field_sets(&source);
            let result = controller_ref.host.as_ref().map(|host| {
                // A previous registration (stale session, re-register
                // after rotation) would collide on the set name.
                let _ = host.unregister(&source);
                host.register(&source, &sets.board)?;
                // The fullscreen passthrough set is best-effort: without
                // it taps outside the chess fields keep their one-frame
                // withholding, nothing else breaks.
                if let Err(err) = host.register(&source, &sets.touch) {
                    warn!("passthrough set registration failed: {err}");
                }
                Ok::<(), DaemonError>(())
            });
            match result {
                Some(Ok(())) => {
                    info!("field set registered");
                    controller_ref.update_placement();
                }
                Some(Err(err)) => {
                    warn!("field set registration failed: {err}");
                    crate::registration_failure::set(err.to_string());
                }
                None => warn!("field set registration skipped: no tangible host"),
            }
            ControlFlow::Break
        });
    }

    /// Connects a `MockSource` for development (`--mock`).
    pub fn use_mock(controller: &Rc<RefCell<Self>>, mock: MockSource) {
        Self::start_event_pump(controller.clone(), mock.events());
        controller.borrow_mut().source = Some(Source::Mock(mock));
    }

    /// Drains the field-event channel into the controller on the main
    /// loop.
    fn start_event_pump(controller: Rc<RefCell<Self>>, events: async_channel::Receiver<FieldEvent>) {
        MainContext::default().spawn_local(async move {
            while let Ok(event) = events.recv().await {
                controller.borrow_mut().on_field_event(event);
            }
        });
    }

    /// Computes the board rect in screen millimeters and builds both
    /// registrations: the chess occupancy set and the fullscreen
    /// `passthrough` set that lets taps outside the field coverage
    /// reach the app without the engine's frame-1 withholding.
    fn build_field_sets(&mut self, source: &GraphQlSource) -> FieldSets {
        // Window size in screen mm comes from the device calibration;
        // the board rect in mm is the rendered board rect scaled by
        // mm-per-pixel of the panel. The px denominator is the monitor
        // geometry - the app runs fullscreen on the desk surface - not
        // the widget size, which can lag behind layout or diverge.
        let Some(host) = &self.host else {
            let builder = FieldSetBuilder::new((0.0, 0.0, 100.0), (100.0, 100.0));
            return builder.build_all();
        };
        let info = host.device_info(source).unwrap_or_default();
        let surface_mm = info.surface_mm().map(SurfaceMm::from).unwrap_or(SurfaceMm::FALLBACK);
        let panel = self.panel_size_px();
        // mm per screen pixel on each axis - the app runs fullscreen,
        // so x and y should agree; the mean absorbs calibration jitter.
        let mm_per_px_axes = surface_mm.with_unit::<()>() / panel.with_unit::<()>();
        let px_per_mm = PixelsPerMm::new(mm_per_px_axes.component_mean().recip());
        let widget_size = self.screen.widget.allocated_size();
        let scene_rect = self.screen.surface.scene.board_rect();
        info!(
            "field set build: panel={panel} -> {:.3}mm/px (x={:.3} y={:.3}), \
             widget={widget_size}, scene_board={scene_rect:?}",
            mm_per_px_axes.component_mean(),
            mm_per_px_axes.x,
            mm_per_px_axes.y
        );
        self.window_mm = surface_mm;
        self.board_mm = self.resolve_board_mm(px_per_mm, panel, surface_mm);
        info!(
            "field set board_mm: ({:.1}, {:.1}, {:.1}) on {:.1}x{:.1}mm surface",
            self.board_mm.x(),
            self.board_mm.y(),
            self.board_mm.side(),
            surface_mm.x,
            surface_mm.y
        );
        let builder = FieldSetBuilder::new(self.board_mm, surface_mm);
        builder.build_all()
    }

    /// The monitor's geometry that hosts our surface - the panel the
    /// touch coordinates are calibrated against. Only its `size` is
    /// consumed; the `x`/`y` position is the multi-monitor layout
    /// offset.
    fn panel_px(&self) -> Option<Rectangle<i32>> {
        let surface = self.screen.widget.native()?.surface()?;
        let monitor = surface.display().monitor_at_surface(&surface)?;
        Some(monitor.geometry().into())
    }

    /// The pixel extent the touch coordinates are calibrated against:
    /// the host monitor's size, falling back to the widget allocation
    /// while the surface has no monitor yet.
    fn panel_size_px(&self) -> Vec2<Pixels> {
        self.panel_px()
            .map(|panel| panel.size)
            .unwrap_or_else(|| self.screen.widget.allocated_size().map(|side| side.max(1)))
            .to_f64()
            .with_unit::<Pixels>()
    }

    /// The board rectangle in screen millimeters: the scene's rendered
    /// board rect scaled by `px_per_mm` - or, while the scene is
    /// unrealized, a centered square at `BOARD_FILL` of the panel's
    /// short edge.
    fn resolve_board_mm(&self, px_per_mm: PixelsPerMm, panel: Vec2<Pixels>, surface_mm: SurfaceMm) -> BoardRectMm {
        if let Some(board_mm) = self.screen.surface.scene.board_rect_mm(px_per_mm) {
            return BoardRectMm::from(board_mm);
        }
        let side = px_per_mm.unscale(Pixels::new(panel.x.min(panel.y)) * BOARD_FILL);
        BoardRectMm::from(Rect::<Millimeters>::centered(surface_mm.half(), Vec2::splat(side)))
    }

    /// One field event from the daemon.
    fn on_field_event(&mut self, event: FieldEvent) {
        self.probe.on_event(&event);
        if self.diagnostics {
            self.screen.surface.scene.update(|state| {
                state.diag_counts = self.probe.counts().iter().map(|(index, count)| (*index, count.as_u32())).collect();
            });
        }
        match self.session.phase() {
            GamePhase::AwaitingPlacement => self.update_placement(),
            GamePhase::InProgress => self.on_game_field_event(event),
            _ => {}
        }
    }

    /// Placement gate evaluation during the start handshake.
    pub(super) fn update_placement(&mut self) {
        if self.session.phase() != GamePhase::AwaitingPlacement {
            return;
        }
        let status = self.gate.check(self.session.position(), &self.probe, self.physical_side());
        self.screen.surface.scene.update(|state| {
            state.missing = status.missing.clone();
            state.foreign = status.unexpected.clone();
            state.ceremony = status.correct.iter().copied().collect();
        });
        // Per-side status lines: each player only sees what concerns
        // them - own placed count, own missing pieces, shared extras.
        let position = self.session.position().clone();
        for side in Side::ALL {
            let own = |square: Square| position.board().piece_at(square).is_some_and(|piece| Side::from(piece.color) == side);
            let placed = status.correct.iter().copied().filter(|square| own(*square)).count();
            let missing: Vec<Square> = status.missing.iter().copied().filter(|square| own(*square)).collect();
            let text = self.placement_line(placed, &missing, &status);
            self.screen.set_instruction(side, &text);
        }
        if status.is_consistent() {
            self.session.confirm_placement();
            info!("placement gate satisfied - game starts");
            self.sync_scene();
        }
    }

    /// One side's handshake status line: `placed/total` plus the first
    /// own missing hint and the first extra-piece hint - or `Ready`
    /// once this side has nothing left to fix.
    fn placement_line(&self, placed: usize, own_missing: &[Square], status: &PlacementStatus) -> String {
        if own_missing.is_empty() && status.unexpected.is_empty() {
            return self.l10n.msg("check-ready").to_string();
        }
        let mut parts = vec![format!("{placed}/{}", placed + own_missing.len())];
        let issues = [
            (PlacementIssue::Missing, own_missing.first()),
            (PlacementIssue::Unexpected, status.unexpected.first()),
        ];
        for (issue, square) in issues {
            if let Some(square) = square {
                let mut args = fluent::FluentArgs::new();
                args.set("square", square.to_string());
                parts.push(self.l10n.msg_args(issue.l10n_key(), &args).to_string());
            }
        }
        parts.join(" - ")
    }

    /// Field events during the game: move inference and zones.
    fn on_game_field_event(&mut self, event: FieldEvent) {
        // While replaying, the physical board only feeds the
        // discrepancy display - no move inference.
        if self.replay_index.is_some() {
            self.update_discrepancy();
            return;
        }
        // Visual feedback: the lifted square glows while a piece is in
        // the air ("light under the figure").
        if event.kind == FieldEventKind::FieldLifted
            && let Some(FieldName::Board(index)) = event.field.as_ref()
        {
            let square = self.geometry.field_to_square(*index);
            let own = self.session.position().board().piece_at(square);
            let lifted = own.filter(|p| Side::from(p.color) == self.session.turn()).map(|_| square);
            self.screen.surface.scene.update(|state| {
                state.lifted = lifted;
                if let Some(lifted) = lifted {
                    state.legal_targets = self.legal_targets_cached(lifted);
                }
            });
        }
        // Graceful return after a rejected intent: lifting the misplaced
        // marker and placing it back on its origin restores the board
        // quietly instead of producing lift/place anomalies.
        if let Some(rejected) = self.rejected_move
            && let Some(FieldName::Board(index)) = event.field.as_ref()
        {
            let square = self.geometry.field_to_square(*index);
            match event.kind {
                FieldEventKind::FieldLifted if square == rejected.to => return,
                FieldEventKind::FieldPlaced if square == rejected.from || square == rejected.to => {
                    // Back on its origin resolves the rejection; dropped
                    // on the same wrong square keeps it pending.
                    self.rejected_move = (square == rejected.to).then_some(rejected);
                    return;
                }
                FieldEventKind::FieldPlaced => self.rejected_move = None,
                _ => {}
            }
        }
        let position = self.session.position().clone();
        for output in self.inference.on_event(&event, &position) {
            match output {
                InferenceOutput::MoveIntent(request) => {
                    self.screen.surface.scene.update(|s| {
                        s.lifted = None;
                        s.pending = None;
                    });
                    self.apply_request(request);
                }
                InferenceOutput::PendingIntent(request) => {
                    // Display-only intent: the destination glows and the
                    // mover's status line asks for the zone press.
                    self.screen.surface.scene.update(|s| s.pending = Some(request.to));
                    self.screen.set_instruction(self.session.turn(), &self.l10n.msg("confirm-pending"));
                }
                InferenceOutput::Cancelled => {
                    self.screen.surface.scene.update(|s| {
                        s.lifted = None;
                        s.legal_targets.clear();
                        s.pending = None;
                    });
                }
                InferenceOutput::Zone(ZoneAction::ConfirmMove { .. }) => {}
                InferenceOutput::Zone(ZoneAction::TrayCount { edge, count }) => {
                    self.update_tray(edge, count);
                }
                InferenceOutput::Zone(ZoneAction::CapCell { side, row, occupied }) => {
                    match side {
                        CapSide::West => self.parked_west.set_occupied(row as usize, occupied),
                        CapSide::East => self.parked_east.set_occupied(row as usize, occupied),
                    }
                    self.sync_scene();
                }
                InferenceOutput::Anomaly(reason) => {
                    warn!("board anomaly: {reason}");
                    self.screen.show_message_for(self.session.turn(), &self.l10n.msg("anomaly-detail"));
                    if reason.needs_resync() {
                        // A gesture violation leaves the inference state
                        // untrustworthy: drop the in-flight interpretation
                        // and re-establish physical truth (FR-TAN-13).
                        self.inference.reset();
                        self.screen.surface.scene.update(|s| {
                            s.lifted = None;
                            s.legal_targets.clear();
                            s.pending = None;
                        });
                        self.resync_occupancy();
                    }
                }
                InferenceOutput::Lagged => self.resync_occupancy(),
            }
        }
        self.update_discrepancy();
        self.refresh_undo_guide();
    }

    /// Physical-vs-logical board mismatch markers (`TangiblesRendered`).
    ///
    /// In the rendered mode the scene draws both layers, so squares
    /// where the physical occupancy diverges from the position get a
    /// persistent ring until the marker is corrected.
    fn update_discrepancy(&self) {
        let discrepant = if self.session.config().tangible_mode == TangibleMode::TangiblesRendered {
            Square::ALL
                .into_iter()
                .filter(|square| {
                    let logical = self.session.position().board().piece_at(*square).is_some();
                    let physical = self.geometry.square_to_field(*square).is_some_and(|f| self.probe.occupied().contains(&f));
                    logical != physical
                })
                .collect()
        } else {
            Vec::new()
        };
        self.screen.surface.scene.update(|state| state.discrepant = discrepant);
    }

    /// Releases this app's daemon registrations (the chess field set) -
    /// called on shutdown so the daemon drops the occupancy zones
    /// instead of keeping a stale `chess` set alive.
    pub fn release_registrations(&mut self) {
        let (Some(host), Some(Source::Daemon(source))) = (&self.host, &self.source) else {
            return;
        };
        match host.unregister(source) {
            Ok(()) => info!("field set unregistered"),
            Err(err) => warn!("unregister failed: {err}"),
        }
    }

    /// Touch positions in scene pixels (board-rect anchored, mm→px).
    fn touches_px(&self, touches: &[TouchPoint]) -> Vec<Vec2<Pixels>> {
        let Some(board) = self.screen.surface.scene.board_rect() else {
            return Vec::new();
        };
        let cell_mm = self.board_mm.cell().as_f64();
        if cell_mm <= 0.0 || board.size.x <= 0.0 {
            return Vec::new();
        }
        let px_per_mm = PixelsPerMm::new((board.size.x / 8.0) / cell_mm);
        let origin = self.board_mm.origin();
        touches.iter().map(|point| board.min + px_per_mm.scale_vec(point.pos - origin)).collect()
    }

    /// Queries live touch points from the active source (`None` on no
    /// source or a transient daemon error - never a fake "empty
    /// board").
    fn query_touches(&self) -> Option<Vec<TouchPoint>> {
        match (&self.host, &self.source) {
            (Some(host), Some(Source::Daemon(source))) => host.touch_points(source).ok(),
            (_, Some(Source::Mock(mock))) => {
                let context = MainContext::default();
                Some(context.block_on(mock.touch_points()).unwrap_or_default())
            }
            _ => None,
        }
    }

    /// Enables the diagnostics overlay (field indices, contact counts,
    /// raw touch dots) and starts the touch-point poll (FR-UI-13).
    pub(crate) fn set_diagnostics(&mut self, enabled: bool) {
        self.diagnostics = enabled;
        self.screen.surface.scene.update(|state| state.diagnostics = enabled);
        if !enabled {
            return;
        }
        glib::timeout_add_local(Duration::from_millis(200), move || {
            with_controller(|controller| {
                let controller = controller.borrow();
                if !controller.diagnostics {
                    return;
                }
                // A failed poll keeps the last dots instead of blanking
                // the overlay.
                if let Some(touches) = controller.query_touches() {
                    let points = controller.touches_px(&touches);
                    controller.screen.surface.scene.update(|state| state.diag_touches = points);
                }
            });
            ControlFlow::Continue
        });
    }

    /// Re-queries touch points after a lagged subscription.
    fn resync_occupancy(&mut self) {
        let Some(touches) = self.query_touches() else {
            return;
        };
        self.probe.refresh(&touches, self.board_mm);
        if self.diagnostics {
            self.screen.surface.scene.update(|state| {
                state.diag_counts = self.probe.counts().iter().map(|(index, count)| (*index, count.as_u32())).collect();
                state.diag_touches = self.touches_px(&touches);
            });
        }
        self.resync_parked(&touches);
        if self.session.phase() == GamePhase::AwaitingPlacement {
            self.update_placement();
        }
    }

    /// Rebuilds parking-cell occupancy from raw touches after a lagged
    /// subscription - the probe only maps board fields, so the cap
    /// strips get their own point-in-rect pass with the same bounds
    /// the field-set builder registers.
    fn resync_parked(&mut self, touches: &[TouchPoint]) {
        self.parked_west.clear();
        self.parked_east.clear();
        let board = self.board_mm;
        let cell = board.cell();
        if cell <= Millimeters::default() {
            return;
        }
        for touch in touches {
            let row = (touch.pos.y - board.y().as_f64()) / cell.as_f64();
            if !(0.0..8.0).contains(&row) {
                continue;
            }
            let row = row as usize;
            let px = Millimeters::new(touch.pos.x);
            if board.x() >= cell && px >= board.x() - cell && px < board.x() {
                self.parked_west.set_occupied(row, true);
            }
            if board.x_max() + cell <= self.window_mm.width() && px >= board.x_max() && px < board.x_max() + cell {
                self.parked_east.set_occupied(row, true);
            }
        }
    }

    /// Updates the captured-material label for a tray zone.
    fn update_tray(&self, edge: TableEdge, count: ContactCount) {
        let panel = if edge == self.geometry.white_edge() {
            &self.screen.surface.white_panel
        } else {
            &self.screen.surface.black_panel
        };
        panel.set_captured(&count.to_string());
    }

    /// Legal targets of a square, cached helper for the scene.
    fn legal_targets_cached(&self, square: Square) -> Vec<Square> {
        self.session.legal_targets(square)
    }
}
