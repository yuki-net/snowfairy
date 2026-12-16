use super::*;

impl Element for SelectableTextElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let text_style = window.text_style();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
        let line_height = text_style
            .line_height
            .to_pixels(font_size.into(), window.rem_size());
        let shaped = self.shaped.clone();
        let selectable = self.entity.read(cx);
        let text = selectable.text.clone();
        let runs = selectable
            .runs
            .clone()
            .unwrap_or_else(|| vec![text_style.to_run(text.len())]);
        let layout_id = window.request_measured_layout(
            Style::default(),
            move |known_dimensions, available_space, window, _| {
                let wrap_width = known_dimensions.width.or(match available_space.width {
                    AvailableSpace::Definite(width) => Some(width),
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
                });
                if let Some(cached) = shaped.borrow().as_ref()
                    && cached.wrap_width == wrap_width
                    && cached.text_style == text_style
                {
                    return cached.size;
                }
                let lines = match window.text_system().shape_text(
                    text.clone(),
                    font_size,
                    &runs,
                    wrap_width,
                    None,
                ) {
                    Ok(lines) => lines.into_iter().collect::<Vec<_>>(),
                    Err(error) => {
                        tracing::warn!(%error, "選択可能テキストのシェイプに失敗しました");
                        Vec::new()
                    }
                };
                let mut size: Size<Pixels> = Size::default();
                for line in &lines {
                    let line_size = line.size(line_height);
                    size.height += line_size.height;
                    size.width = size.width.max(line_size.width).ceil();
                }
                *shaped.borrow_mut() = Some(ShapedText {
                    lines,
                    line_height,
                    wrap_width,
                    text_style: text_style.clone(),
                    size,
                    bounds: None,
                });
                size
            },
        );
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        if let Some(shaped) = self.shaped.borrow_mut().as_mut() {
            shaped.bounds = Some(bounds);
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // 要素の外へ出たドラッグ移動も受けるため、window の listener を毎フレーム登録する。
        let entity = self.entity.downgrade();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble
                && let Some(entity) = entity.upgrade()
            {
                entity.update(cx, |selectable, cx| selectable.drag_to(event.position, cx));
            }
        });
        let selection = self.entity.read(cx).selection.clone();
        let shaped = self.shaped.borrow();
        let Some(shaped) = shaped.as_ref() else {
            return;
        };
        let highlight = theme::colors(cx).editor_selection;
        for quad in shaped.selection_bounds(&selection) {
            window.paint_quad(fill(quad, highlight));
        }
        let mut origin = bounds.origin;
        for line in &shaped.lines {
            if let Err(error) = line.paint(
                origin,
                shaped.line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            ) {
                tracing::warn!(%error, "選択可能テキストの描画に失敗しました");
                return;
            }
            origin.y += line.size(shaped.line_height).height;
        }
    }
}
