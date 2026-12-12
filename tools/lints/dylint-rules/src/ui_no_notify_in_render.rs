//! 描画中に `cx.notify()` を呼んでいる箇所を検出する。

use rustc_errors::DiagDecorator;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::intravisit::{self, Visitor};
use rustc_hir::{Body, Expr, ExprKind, FnDecl, Item, ItemKind};
use rustc_lint::{LateContext, LateLintPass, LintContext};
use rustc_span::Span;
use rustc_span::def_id::LocalDefId;

dylint_linting::declare_lint! {
    /// 描画中に notify すると次のフレームを予約し、描画がループする。
    pub UI_NO_NOTIFY_IN_RENDER,
    Warn,
    "描画中に `notify` を呼んでいる"
}

/// 描画フェーズとみなす trait。GPUI はこれらを UI thread で呼ぶ。
const RENDER_TRAITS: [&str; 3] = ["Render", "RenderOnce", "Element"];

#[derive(Default)]
pub struct UiNoNotifyInRender {
    render_items: Vec<LocalDefId>,
}

dylint_linting::impl_lint_pass!(UiNoNotifyInRender => [UI_NO_NOTIFY_IN_RENDER]);

impl<'tcx> LateLintPass<'tcx> for UiNoNotifyInRender {
    fn check_item(&mut self, cx: &LateContext<'tcx>, item: &'tcx Item<'tcx>) {
        let ItemKind::Impl(impl_) = item.kind else {
            return;
        };
        let Some(header) = impl_.of_trait else {
            return;
        };
        let Res::Def(DefKind::Trait, trait_def_id) = header.trait_ref.path.res else {
            return;
        };
        let name = cx.tcx.item_name(trait_def_id);
        if !RENDER_TRAITS.iter().any(|render| *render == name.as_str()) {
            return;
        }
        self.render_items
            .extend(impl_.items.iter().map(|item| item.owner_id.def_id));
    }

    fn check_fn(
        &mut self,
        cx: &LateContext<'tcx>,
        _: rustc_hir::intravisit::FnKind<'tcx>,
        _: &'tcx FnDecl<'tcx>,
        body: &'tcx Body<'tcx>,
        _: Span,
        def_id: LocalDefId,
    ) {
        if !self.render_items.contains(&def_id) {
            return;
        }
        let mut visitor = NotifyCalls { hits: Vec::new() };
        visitor.visit_expr(body.value);
        for span in visitor.hits {
            cx.emit_span_lint(
                UI_NO_NOTIFY_IN_RENDER,
                span,
                DiagDecorator(|diag| {
                    diag.primary_message("描画中に `notify` を呼んでいる");
                }),
            );
        }
    }
}

struct NotifyCalls {
    hits: Vec<Span>,
}

impl<'tcx> Visitor<'tcx> for NotifyCalls {
    fn visit_expr(&mut self, expr: &'tcx Expr<'tcx>) {
        if let ExprKind::MethodCall(segment, ..) = expr.kind
            && segment.ident.name.as_str() == "notify"
        {
            self.hits.push(expr.span);
        }
        intravisit::walk_expr(self, expr);
    }
}
