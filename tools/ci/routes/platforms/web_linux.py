"""Web route の Linux 追加 step: Playwright ブラウザーの導入と E2E。

E2E（`npm run test:e2e`）は実 Host と実ブラウザーで Workbench の同時操作を
検証する。ブラウザーが無い環境では実行できないため、ここで導入してから
テストする。対象 path は Workbench 同期経路と E2E 自体に絞る。
"""

from tools.ci.model import Step

E2E_PATHS = (
    "apps/web/e2e/",
    "apps/web/package.json",
    "apps/web/package-lock.json",
    "crates/sf-protocol/src/workbench/",
    "crates/sf-workspace/src/client_state/workbench_sync/mod.rs",
    "crates/sf-workspace/src/client_state/workbench_sync/",
    "crates/sf-workspace/src/client_state/web_host/",
    "crates/sf-client/src/workbench.rs",
    "crates/sf-app-web-wasm/",
    "crates/sf-app-persistence/src/host.rs",
)

STEPS = (
    Step(
        "Install Playwright browsers",
        ["{npx}", "-y", "playwright@1.65.2", "install", "--with-deps", "chromium"],
        paths=E2E_PATHS,
        timeout_minutes=10,
    ),
    Step(
        "Test Web E2E workbench concurrency",
        ["{npm}", "run", "test:e2e"],
        paths=E2E_PATHS,
        timeout_minutes=15,
    ),
)
