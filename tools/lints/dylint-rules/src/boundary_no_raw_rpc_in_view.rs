//! view 層からの wire/RPC 直接利用を検出する。

use rustc_errors::DiagDecorator;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::{Expr, ExprKind, QPath, TyKind};
use rustc_lint::{LateContext, LateLintPass, LintContext};
use rustc_span::Span;

dylint_linting::declare_lint! {
    /// view が wire protocol を直接使うと、状態・サービス層の境界を飛び越える。
    pub BOUNDARY_NO_RAW_RPC_IN_VIEW,
    Warn,
    "view が wire/RPC の API を直接使っている"
}

/// wire protocol の型。view は状態・サービス層の公開 API だけを使う。
const RAW_TYPES: [&str; 4] = [
    "RequestBody",
    "ResponseBody",
    "RequestEnvelope",
    "ResponseEnvelope",
];

/// wire protocol を直接叩くメソッド。
const RAW_METHODS: [&str; 3] = ["send_request", "raw_request", "dispatch_raw"];

#[derive(Default)]
pub struct BoundaryNoRawRpcInView;

dylint_linting::impl_lint_pass!(BoundaryNoRawRpcInView => [BOUNDARY_NO_RAW_RPC_IN_VIEW]);

impl<'tcx> LateLintPass<'tcx> for BoundaryNoRawRpcInView {
    fn check_ty(
        &mut self,
        cx: &LateContext<'tcx>,
        ty: &'tcx rustc_hir::Ty<'tcx, rustc_hir::AmbigArg>,
    ) {
        if !in_view(cx, ty.span) {
            return;
        }
        let ty = ty.as_unambig_ty();
        let TyKind::Path(ref qpath) = ty.kind else {
            return;
        };
        if let Some(name) = resolved_type_name(cx, qpath, ty.hir_id) {
            emit(cx, ty.span, &name);
        }
    }

    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) {
        if !in_view(cx, expr.span) {
            return;
        }
        match expr.kind {
            ExprKind::MethodCall(segment, ..) => {
                let name = segment.ident.name.as_str();
                if RAW_METHODS.iter().any(|method| *method == name) {
                    cx.emit_span_lint(
                        BOUNDARY_NO_RAW_RPC_IN_VIEW,
                        expr.span,
                        DiagDecorator(|diag| {
                            diag.primary_message(format!(
                                "view が raw RPC の `{name}` を直接呼んでいる"
                            ));
                        }),
                    );
                }
            }
            ExprKind::Path(ref qpath) => {
                if let Some(name) = resolved_type_name(cx, qpath, expr.hir_id) {
                    emit(cx, expr.span, &name);
                }
            }
            ExprKind::Struct(qpath, ..) => {
                if let Some(name) = resolved_type_name(cx, qpath, expr.hir_id) {
                    emit(cx, expr.span, &name);
                }
            }
            _ => {}
        }
    }
}

/// 解決済みの型名が wire protocol の型なら、その名前を返す。
fn resolved_type_name(
    cx: &LateContext<'_>,
    qpath: &QPath<'_>,
    hir_id: rustc_hir::HirId,
) -> Option<String> {
    let Res::Def(kind, def_id) = cx.qpath_res(qpath, hir_id) else {
        return None;
    };
    if !matches!(
        kind,
        DefKind::Struct | DefKind::Enum | DefKind::Union | DefKind::TyAlias
    ) {
        return None;
    }
    let name = cx.tcx.item_name(def_id);
    RAW_TYPES
        .iter()
        .any(|raw| *raw == name.as_str())
        .then(|| name.as_str().to_string())
}

fn emit(cx: &LateContext<'_>, span: Span, name: &str) {
    cx.emit_span_lint(
        BOUNDARY_NO_RAW_RPC_IN_VIEW,
        span,
        DiagDecorator(|diag| {
            diag.primary_message(format!("view が wire protocol の `{name}` を使っている"));
        }),
    );
}

/// 現在の式・型が `view/` 配下の file にあるか。
fn in_view(cx: &LateContext<'_>, span: Span) -> bool {
    let filename = cx.sess().source_map().span_to_filename(span);
    filename
        .prefer_local_unconditionally()
        .to_string()
        .replace('\\', "/")
        .contains("/view/")
}
