use muninn_domain::*;

const BASE: u128 = 0x0194_8db0_0000_7000_8000_0000_0000_0000;

fn op(n: u128) -> OperationId {
    OperationId::try_from(BASE + n).unwrap()
}

fn scoped<T>(id: T) -> Scoped<T> {
    Scoped {
        operation: op(1),
        id,
    }
}

fn user(n: u128) -> Actor {
    scoped(Principal::User(UserId::try_from(BASE + n).unwrap()))
}

fn time(seconds: i64) -> Timestamp {
    Timestamp::new(seconds, 0).unwrap()
}

fn key() -> Scoped<EventId> {
    scoped(EventId::try_from(BASE + 10).unwrap())
}

fn source(n: u128) -> Scoped<SourceId> {
    scoped(SourceId::try_from(BASE + n).unwrap())
}

fn observation(id: Option<&str>, fields: &[(&str, &str)]) -> Observation {
    Observation::new(SchemaVersion::V1, id, "type", time(0), "summary", fields).unwrap()
}

fn event(original: Observation) -> Event {
    Event::new(key(), source(3), user(4), time(2), original).unwrap()
}

#[test]
fn ids_require_version_seven_and_rfc_variant() {
    for bad in [
        0,
        u128::MAX,
        BASE ^ (1 << 76),
        BASE ^ (1 << 62),
        BASE ^ (1 << 63),
    ] {
        assert_eq!(EventId::try_from(bad), Err(DomainError::InvalidId));
    }
    assert_eq!(op(1).bits(), BASE + 1);
}

#[test]
fn operations_validate_and_preserve_creator() {
    let creator = UserId::try_from(BASE).unwrap();
    for invalid in ["", "   ", "bad\0name", &"a".repeat(129)] {
        assert!(Operation::new(op(1), invalid, creator, time(0)).is_err());
    }
    let record = Operation::new(op(1), "Example", creator, time(0)).unwrap();
    assert_eq!(record.id(), op(1));
    assert_eq!(record.creator(), creator);
    assert_eq!(record.name(), "Example");
    assert_eq!(record.status(), OperationStatus::Active);
    let archived = Operation::restore(
        record.id(),
        record.name(),
        creator,
        record.created_at(),
        OperationStatus::Archived,
    )
    .unwrap();
    assert_eq!(archived.status(), OperationStatus::Archived);
}

#[test]
fn timestamps_are_exact_even_before_epoch_and_at_year_boundaries() {
    assert_eq!(Timestamp::new(-1, 999_999_000).unwrap().unix_micros(), -1);
    assert_eq!(Timestamp::new(0, 1000).unwrap().unix_micros(), 1);
    assert_eq!(time(-62_135_596_800).unix_micros(), -62_135_596_800_000_000);
    assert_eq!(
        Timestamp::new(253_402_300_799, 999_999_000)
            .unwrap()
            .unix_micros(),
        253_402_300_799_999_999
    );
    for (s, n) in [
        (i64::MIN, 0),
        (-62_135_596_801, 0),
        (253_402_300_800, 0),
        (i64::MAX, 0),
        (0, 1),
        (0, 1_000_000_000),
    ] {
        assert_eq!(Timestamp::new(s, n), Err(DomainError::InvalidTimestamp));
    }
}

#[test]
fn bounded_schema_and_observation_fields() {
    assert_eq!(SchemaVersion::try_from(1), Ok(SchemaVersion::V1));
    for version in [0, 2, u32::MAX] {
        assert_eq!(
            SchemaVersion::try_from(version),
            Err(DomainError::UnsupportedSchema)
        );
    }
    let make = |id: Option<&str>, kind: &str, summary: &str, fields: &[(&str, &str)]| {
        Observation::new(SchemaVersion::V1, id, kind, time(0), summary, fields)
    };
    let summary = "é".repeat(2048);
    assert!(make(Some(&"s".repeat(256)), &"t".repeat(128), &summary, &[]).is_ok());
    assert!(make(Some(""), "x", "x", &[]).is_err());
    assert!(make(Some(&"s".repeat(257)), "x", "x", &[]).is_err());
    assert!(make(None, &"x".repeat(129), "x", &[]).is_err());
    assert!(make(None, "x", &(summary + "x"), &[]).is_err());
    assert!(make(None, "x", " ", &[]).is_err());
    assert!(make(None, "x", "x", &[("a", "1"), ("a", "2")]).is_err());
    assert!(make(None, "x", "x", &[("a", "x\0")]).is_err());
    assert!(make(None, "x", "x", &[("a", &"x".repeat(4097))]).is_err());
    assert!(make(None, "x", "x", &[(&"a".repeat(129), "x")]).is_err());
}

#[test]
fn aggregate_limits_apply_to_distinct_attributes() {
    let keys = (0..65).map(|n| format!("{n:02}")).collect::<Vec<_>>();
    let value = "x".repeat(510);
    let attrs: Vec<_> = keys
        .iter()
        .map(|key| (key.as_str(), value.as_str()))
        .collect();
    let make = |fields: &[(&str, &str)]| {
        Observation::new(SchemaVersion::V1, None, "x", time(0), "x", fields)
    };
    assert!(make(&attrs[..64]).is_ok());
    let mut too_many = attrs.clone();
    too_many[64] = ("z", "");
    too_many[0] = ("00", "");
    assert!(make(&too_many).is_err());
    let mut too_large = attrs[..64].to_vec();
    too_large[0] = ("abc", &value);
    assert!(make(&too_large).is_err());
}

#[test]
fn canonical_encoding_is_sorted_framed_and_independent_of_receipt() {
    let original = observation(None, &[("b", "2"), ("a", "1")]);
    let reordered = observation(None, &[("a", "1"), ("b", "2")]);
    assert!(original == reordered);
    assert_eq!(original.canonical_bytes(), b"\x01\0\0\0\0\0\0\0\x04type\0\0\0\0\0\0\0\0\0\0\0\x07summary\0\0\0\x01a\0\0\0\x011\0\0\0\x01b\0\0\0\x012");
    let a = event(original);
    let b = Event::new(key(), source(3), user(5), time(3), reordered).unwrap();
    assert_eq!(a.digest(), b.digest());
    // SHA-256 of the independent byte fixture above, checked with hashlib.
    assert_eq!(
        a.digest(),
        &[
            0xe1, 0xa4, 0x36, 0x57, 0x0c, 0x25, 0x7d, 0xb0, 0x26, 0xa1, 0xb3, 0x09, 0x7f, 0x7a,
            0x0c, 0x00, 0x85, 0x99, 0x20, 0xe3, 0x02, 0x04, 0x0b, 0x6b, 0x04, 0xc0, 0x3e, 0xdf,
            0xd1, 0xf4, 0xa5, 0xd9,
        ]
    );
    assert_eq!(a.original().occurred_at(), time(0));
    assert_eq!(b.received_at(), time(3));
    assert_eq!(b.actor(), user(5));
    assert_ne!(
        event(observation(None, &[("a", "bc")])).digest(),
        event(observation(None, &[("ab", "c")])).digest()
    );
    assert_ne!(
        a.digest(),
        event(observation(Some("id"), &[("b", "2"), ("a", "1")])).digest()
    );
}

#[test]
fn source_identity_is_optional_and_scoped_independently_of_request_retries() {
    assert!(event(observation(None, &[])).source_identity().is_none());
    let original = observation(Some("external"), &[]);
    let a = event(original.clone());
    let b = Event::new(key(), source(4), user(4), time(2), original.clone()).unwrap();
    let other = Scoped {
        operation: op(2),
        ..source(3)
    };
    assert!(a.source_identity() != original.source_identity(other));
    assert!(a.source_identity() == original.source_identity(source(3)));
    let service = scoped(Principal::Service(ServiceId::try_from(BASE + 4).unwrap()));
    let c = Event::new(key(), source(3), service, time(3), original).unwrap();
    assert_eq!(c.actor(), service);
    assert!(a.source_identity() != b.source_identity());
    assert!(a.source_identity() == c.source_identity());
    assert_eq!(a.source_identity().unwrap().external_id(), "external");
    let retry = |caller| RequestIdentity {
        caller,
        key: IdempotencyKey::new("retry").unwrap(),
    };
    assert!(retry(user(4)) == retry(user(4)));
    assert!(retry(user(4)) != retry(service));
    assert!(
        retry(user(4))
            != retry(Actor {
                operation: op(2),
                ..user(4)
            })
    );
    for invalid in ["", "a b", "a\n", &"x".repeat(129)] {
        assert!(IdempotencyKey::new(invalid).is_err());
    }
    assert_eq!(
        IdempotencyKey::new(&"x".repeat(128))
            .unwrap()
            .as_str()
            .len(),
        128
    );
}

#[test]
fn stale_annotation_edit_retains_both_attributed_snapshots() {
    let id = scoped(AnnotationId::try_from(BASE + 20).unwrap());
    let first = AnnotationRevision::first(
        id,
        key(),
        user(4),
        time(2),
        Annotation::new("initial").unwrap(),
    )
    .unwrap();
    let second = first
        .revise(1, user(5), time(3), Annotation::new("updated").unwrap())
        .unwrap();
    assert_eq!(
        second
            .revise(1, user(4), time(4), Annotation::new("stale").unwrap())
            .err(),
        Some(DomainError::VersionConflict {
            expected: 1,
            actual: 2
        })
    );
    assert_eq!(first.author(), user(4));
    assert_eq!(first.content().body(), "initial");
    assert_eq!(first.at(), time(2));
    assert_eq!(second.author(), user(5));
    assert_eq!(second.content().body(), "updated");
    assert_eq!(second.key(), first.key());
    assert_eq!(second.event(), first.event());
    assert_eq!(second.version(), 2);
    assert_eq!(second.at(), time(3));
}

#[test]
fn corrections_preserve_original_bytes_digest_and_prior_reason() {
    let record = event(observation(Some("upstream"), &[("item", "original")]));
    let before = record.original().canonical_bytes();
    let digest = *record.digest();
    let id = scoped(CorrectionId::try_from(BASE + 21).unwrap());
    let first = CorrectionRevision::first(
        id,
        record.key(),
        user(4),
        time(3),
        Correction::new("typo", "changed").unwrap(),
    )
    .unwrap();
    let second = first
        .revise(
            1,
            user(5),
            time(4),
            Correction::new("clarify", "revised").unwrap(),
        )
        .unwrap();
    assert_eq!(second.version(), 2);
    assert_eq!(second.event(), record.key());
    assert_eq!(second.content().content(), "revised");
    assert_eq!(second.content().reason(), "clarify");
    assert_eq!(second.author(), user(5));
    assert_eq!(first.content().content(), "changed");
    assert_eq!(first.content().reason(), "typo");
    assert_eq!(first.author(), user(4));
    assert_eq!(record.original().canonical_bytes(), before);
    assert_eq!(record.digest(), &digest);
    assert_eq!(record.original().attributes()["item"], "original");
}

#[test]
fn revision_bounds_and_version_overflow_fail_closed() {
    assert!(Correction::new(" ", "text").is_err());
    assert!(Correction::new(&"x".repeat(1025), "text").is_err());
    assert!(Correction::new("reason", "").is_err());
    assert!(Correction::new("reason", &"x".repeat(16385)).is_err());
    assert!(Annotation::new(&"x".repeat(16385)).is_err());
    let last = AnnotationRevision::restore(
        scoped(AnnotationId::try_from(BASE + 2).unwrap()),
        key(),
        std::num::NonZeroU32::MAX,
        user(4),
        time(1),
        Annotation::new("last").unwrap(),
    )
    .unwrap();
    assert_eq!(
        last.revise(
            u32::MAX,
            user(4),
            time(2),
            Annotation::new("overflow").unwrap()
        )
        .err(),
        Some(DomainError::VersionExhausted)
    );
}

#[test]
fn reject_cross_operation_sources_actors_and_revision_targets() {
    let foreign = Actor {
        operation: op(2),
        ..user(4)
    };
    let foreign_source = Scoped {
        operation: op(2),
        ..source(3)
    };
    let foreign_event = Scoped {
        operation: op(2),
        ..key()
    };
    let mismatch = Some(DomainError::OperationMismatch);
    assert_eq!(
        Event::new(
            key(),
            foreign_source,
            user(4),
            time(1),
            observation(None, &[])
        )
        .err(),
        mismatch
    );
    assert_eq!(
        Event::new(key(), source(3), foreign, time(1), observation(None, &[])).err(),
        mismatch
    );
    let id = scoped(AnnotationId::try_from(BASE + 20).unwrap());
    let body = Annotation::new("note").unwrap();
    assert_eq!(
        AnnotationRevision::first(id, foreign_event, user(4), time(1), body.clone()).err(),
        mismatch
    );
    assert_eq!(
        AnnotationRevision::first(id, key(), foreign, time(1), body.clone()).err(),
        mismatch
    );
    let first = AnnotationRevision::first(id, key(), user(4), time(1), body.clone()).unwrap();
    assert_eq!(first.revise(0, foreign, time(2), body).err(), mismatch);
}
