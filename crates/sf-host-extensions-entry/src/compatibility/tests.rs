use super::*;

fn contract(value: &str) -> ContractId {
    ContractId::try_new(value).unwrap()
}

fn version(value: &str) -> Version {
    Version::parse(value).unwrap()
}

fn requirement(contract_id: &str, minimum: &str, maximum: &str) -> ContractRequirement {
    ContractRequirement::new(contract(contract_id), version(minimum), version(maximum)).unwrap()
}

#[test]
fn the_current_host_provides_the_package_contract() {
    let host = HostContracts::current();
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, "1.0.0", "1.0.0")])
            .is_ok()
    );
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, "0.9.0", "1.2.0")])
            .is_ok()
    );
}

#[test]
fn multiple_versions_of_a_contract_can_coexist() {
    for versions in [["1.0.0", "2.0.0"], ["2.0.0", "1.0.0"]] {
        let host = HostContracts::new(versions.map(|v| (contract("snowfairy.pty"), version(v))));
        assert!(
            host.check(&[requirement("snowfairy.pty", "1.0.0", "1.9.0")])
                .is_ok()
        );
        assert!(
            host.check(&[requirement("snowfairy.pty", "2.0.0", "2.9.0")])
                .is_ok()
        );
        assert!(matches!(
            host.check(&[requirement("snowfairy.pty", "3.0.0", "3.9.0")]),
            Err(Incompatibility::VersionOutOfRange { provided, .. }) if provided.len() == 2
        ));
    }
    let host = HostContracts::new([
        (contract("snowfairy.pty"), version("1.0.0")),
        (contract("snowfairy.pty"), version("1.2.0")),
        (contract("snowfairy.pty"), version("2.0.0")),
    ]);
    assert_eq!(
        host.resolve(&requirement("snowfairy.pty", "1.0.0", "1.9.0")),
        Ok(&version("1.2.0"))
    );
}

#[test]
fn out_of_range_and_unprovided_contracts_are_incompatible() {
    let host = HostContracts::current();
    assert!(matches!(
        host.check(&[requirement(EXTENSION_CONTRACT, "2.0.0", "2.9.0")]),
        Err(Incompatibility::VersionOutOfRange { .. })
    ));
    // 範囲の端を含む。1.0.0 は Host の版であり、上限側の比較を落とさない。
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, "0.1.0", "1.0.0")])
            .is_ok()
    );
    assert!(matches!(
        host.check(&[requirement("snowfairy.extension.wasm", "1.0.0", "1.0.0")]),
        Err(Incompatibility::UnprovidedContract { .. })
    ));
    // 1 つでも満たさなければ非互換。
    assert!(
        host.check(&[
            requirement(EXTENSION_CONTRACT, "1.0.0", "1.0.0"),
            requirement("snowfairy.unknown", "1.0.0", "1.0.0"),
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
fn reversed_ranges_are_rejected() {
    assert!(
        ContractRequirement::new(
            contract(EXTENSION_CONTRACT),
            version("1.1.0"),
            version("1.0.0")
        )
        .is_err()
    );
}

#[test]
fn build_metadata_does_not_affect_compatibility() {
    let host = HostContracts::current();
    // SemVer の precedence は build metadata を無視する。`1.0.0+vendor` を要求する
    // package を、Host の `1.0.0` と互換として扱う。
    assert!(
        host.check(&[requirement(
            EXTENSION_CONTRACT,
            "1.0.0+vendor",
            "1.0.0+vendor"
        )])
        .is_ok()
    );
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, "1.0.0+a", "1.0.0+b")])
            .is_ok(),
        "build metadata だけが違う範囲を逆転と判定しない"
    );
    // precedence が同じなら、build metadata の大小に関わらず逆転ではない。
    // `1.0.0+b` から `1.0.0+a` は既定順序では逆転だが、precedence では等しい。
    assert!(
        host.check(&[requirement(EXTENSION_CONTRACT, "1.0.0+b", "1.0.0+a")])
            .is_ok(),
        "既定順序が逆転と判定する範囲を、precedence は逆転としない"
    );
    // precedence が違えば従来どおり非互換。
    assert!(
        host.check(&[requirement(
            EXTENSION_CONTRACT,
            "1.0.1+vendor",
            "1.0.1+vendor"
        )])
        .is_err()
    );
}
