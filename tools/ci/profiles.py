"""実行プロファイル（GitHub Actions の job 単位）。

検証スイート（route）は「何を保証するか」、プロファイルは「どう実行するか」。
独立した並列 lane として定義し、cache を共有できる lane は同じキーを読む。
matrix の job 名は `<検証内容> / <OS>`。
"""

from __future__ import annotations

from dataclasses import dataclass

from tools.ci.model import OS_LABELS, RUNNERS
from tools.ci.routes import ORDER, ROUTES, route_for


@dataclass(frozen=True)
class Profile:
    key: str
    name: str
    checks: tuple[str, ...]
    timeout_minutes: int
    cache: bool = False
    cache_key: str = ""
    cache_save_os: tuple[str, ...] = ()
    cache_workspace_crates: bool = False


PROFILES: tuple[Profile, ...] = (
    Profile(
        key="repository",
        name="Repository",
        checks=("repository", "dev_commands"),
        timeout_minutes=30,
    ),
    Profile(
        key="format",
        name="Format",
        checks=("format",),
        timeout_minutes=10,
    ),
    # clippy は RUSTC_WRAPPER が変わるため native と成果物を共有できない。
    # 依存キャッシュだけは Rust Core の -core を読み、保存は core に任せる。
    Profile(
        key="lint",
        name="Lint",
        checks=("lint",),
        timeout_minutes=60,
        cache=True,
        cache_key="-core",
    ),
    Profile(
        key="dylint",
        name="Dylint",
        checks=("dylint",),
        timeout_minutes=60,
        cache=True,
        cache_key="-dylint",
        cache_save_os=("windows",),
    ),
    Profile(
        key="core",
        name="Rust Core",
        checks=("rust_core",),
        timeout_minutes=60,
        cache=True,
        cache_key="-core",
        cache_save_os=("windows", "linux"),
        cache_workspace_crates=True,
    ),
    Profile(
        key="host",
        name="Host",
        checks=("host",),
        timeout_minutes=45,
        cache=True,
        cache_key="-core",
        cache_workspace_crates=True,
    ),
    Profile(
        key="extensions",
        name="Extensions",
        checks=("extensions",),
        timeout_minutes=60,
        cache=True,
        cache_key="-core",
        cache_workspace_crates=True,
    ),
    Profile(
        key="desktop",
        name="Desktop",
        checks=("desktop",),
        timeout_minutes=90,
        cache=True,
        cache_key="-desktop",
        cache_save_os=("windows",),
        cache_workspace_crates=True,
    ),
    Profile(
        key="web",
        name="Web",
        checks=("web",),
        timeout_minutes=40,
        cache=True,
        cache_key="-web",
        cache_save_os=("windows", "linux"),
    ),
)

_PROFILE_BY_CHECK: dict[str, Profile] = {}
for _profile in PROFILES:
    for _check in _profile.checks:
        if _check in _PROFILE_BY_CHECK:
            raise ValueError(
                f"{_check}: 複数の実行プロファイルに属している "
                f"({_PROFILE_BY_CHECK[_check].key}, {_profile.key})"
            )
        _PROFILE_BY_CHECK[_check] = _profile


def profile_for(check: str) -> Profile:
    try:
        return _PROFILE_BY_CHECK[check]
    except KeyError:
        raise SystemExit(f"unknown check: {check}\nknown checks: {', '.join(ORDER)}") from None


def profile_for_key(key: str) -> Profile:
    for profile in PROFILES:
        if profile.key == key:
            return profile
    raise SystemExit(
        f"unknown execution profile: {key}\nknown profiles: {', '.join(p.key for p in PROFILES)}"
    )


def profile_oses(profile: Profile) -> set[str]:
    return {os_name for check in profile.checks for os_name in route_for(check).runs_on}


def check_order(checks: list[str] | tuple[str, ...]) -> tuple[str, ...]:
    wanted = set(checks)
    return tuple(key for key in ORDER if key in wanted)


def profile_name(profile: Profile, os_name: str) -> str:
    return " / ".join([profile.name, OS_LABELS[os_name]])


def validate_profiles(profiles: tuple[Profile, ...] | None = None) -> None:
    profiles = profiles or PROFILES
    checks_seen = [check for profile in profiles for check in profile.checks]
    if sorted(checks_seen) != sorted(ORDER):
        missing = sorted(set(ORDER) - set(checks_seen))
        extra = sorted(set(checks_seen) - set(ORDER))
        raise ValueError(
            "実行プロファイルが route を過不足なく覆っていない"
            + (f" (missing: {', '.join(missing)})" if missing else "")
            + (f" (extra: {', '.join(extra)})" if extra else "")
        )

    writers: dict[tuple[str, str], str] = {}
    for profile in profiles:
        if profile.cache_save_os and not profile.cache:
            raise ValueError(f"{profile.key}: cache 無しで cache_save_os を指定しない")
        oses = profile_oses(profile)
        for os_name in profile.cache_save_os:
            if os_name not in oses:
                raise ValueError(
                    f"{profile.key}: cache_save_os の {os_name} は profile の OS に無い"
                )
            slot = (os_name, profile.cache_key)
            if slot in writers:
                raise ValueError(
                    f"{profile.key}: {os_name} のキー rust-{os_name}{profile.cache_key} を "
                    f"{writers[slot]} も保存する（保存者は 1 profile だけ）"
                )
            writers[slot] = profile.key
    for profile in profiles:
        if not profile.cache:
            continue
        for os_name in profile_oses(profile):
            if os_name not in RUNNERS:
                continue
            if (os_name, profile.cache_key) not in writers:
                raise ValueError(
                    f"{profile.key}: {os_name} のキー rust-{os_name}{profile.cache_key} を "
                    "保存する profile が無い"
                )

    for profile in profiles:
        toolchains = {route_for(check).toolchain for check in profile.checks}
        if len(toolchains) != 1:
            raise ValueError(
                f"{profile.key}: 1 job に異なる toolchain を混ぜない ({', '.join(sorted(toolchains))})"
            )


validate_profiles()
