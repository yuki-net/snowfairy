use super::*;

fn contract(value: &str) -> ContractId {
    ContractId::try_new(value).unwrap()
}

fn version(value: &str) -> Version {
    Version::parse(value).unwrap()
}

fn requirement(contract_id: &str, requirement: &str) -> ContractRequirement {
    ContractRequirement::new(
        contract(contract_id),
        VersionReq::parse(requirement).unwrap(),
    )
}

#[test]
fn the_current_host_provides_the_package_contract() {
    let host = HostContracts::current();
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, "1.0.0")])
            .is_ok()
    );
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, "=1.0.0")])
            .is_ok()
    );
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, ">=0.9.0, <1.2.0")])
            .is_ok()
    );
}

#[test]
fn a_bare_version_is_a_caret_requirement() {
    // manifest に `extension = "1.0.0"` と書いたときの意味を固定する。Cargo の依存指定と
    // 同じく `^1.0.0` として読む。
    let host = HostContracts::current();
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, "1.0.0")])
            .is_ok()
    );
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, "^1.9")])
            .is_err()
    );
}

#[test]
fn multiple_versions_of_a_contract_can_coexist() {
    for versions in [["1.0.0", "2.0.0"], ["2.0.0", "1.0.0"]] {
        let host = HostContracts::new(versions.map(|v| (contract("snowfairy.pty"), version(v))));
        assert!(host.check(&[requirement("snowfairy.pty", "1.0.0")]).is_ok());
        assert!(host.check(&[requirement("snowfairy.pty", "2.0.0")]).is_ok());
        assert!(matches!(
            host.check(&[requirement("snowfairy.pty", "3.0.0")]),
            Err(Incompatibility::VersionOutOfRange { provided, .. }) if provided.len() == 2
        ));
    }
    let host = HostContracts::new([
        (contract("snowfairy.pty"), version("1.0.0")),
        (contract("snowfairy.pty"), version("1.2.0")),
        (contract("snowfairy.pty"), version("2.0.0")),
    ]);
    assert_eq!(
        host.resolve(&requirement("snowfairy.pty", "1.0.0")),
        Ok(&version("1.2.0"))
    );
}

#[test]
fn out_of_range_and_unprovided_contracts_are_incompatible() {
    let host = HostContracts::current();
    assert!(matches!(
        host.check(&[requirement(EXTENSION_CONTRACT, "2.0.0")]),
        Err(Incompatibility::VersionOutOfRange { .. })
    ));
    assert!(matches!(
        host.check(&[requirement("snowfairy.extension.wasm", "1.0.0")]),
        Err(Incompatibility::UnprovidedContract { .. })
    ));
    // 1 つでも満たさなければ非互換。
    assert!(
        host.check(&[
            requirement(EXTENSION_CONTRACT, "1.0.0"),
            requirement("snowfairy.unknown", "1.0.0"),
        ])
        .is_err()
    );
}

#[test]
fn contract_ids_are_lowercase_path_safe() {
    for value in ["snowfairy.extension", "a.b-c_d", "x"] {
        assert!(ContractId::try_new(value).is_ok(), "{value}");
    }
    for value in [
        "",
        " ",
        "Snowfairy.Extension",
        ".a",
        "a.",
        "a/b",
        "a\\b",
        "a:b",
    ] {
        assert!(ContractId::try_new(value).is_err(), "{value}");
    }
    assert!(ContractId::try_new("a".repeat(MAX_CONTRACT_ID_BYTES + 1)).is_err());
}

#[test]
fn build_metadata_does_not_affect_compatibility() {
    // SemVer の precedence は build metadata を無視する。`1.0.0+vendor` を提供する
    // Host を、`=1.0.0` を要求する package と互換として扱う。
    let host = HostContracts::new([(contract(EXTENSION_CONTRACT), version("1.0.0+vendor"))]);
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, "=1.0.0")])
            .is_ok()
    );
}
