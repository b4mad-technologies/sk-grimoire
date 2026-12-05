//! ADR-0175: kernel-computed facts are DSL terms of their own.
//!
//! A value the kernel computes is read as `<subject>.<term>`, parses to
//! `Op::ReadKernelFact`, and is looked up in `EvaluationContext::kernel_facts`
//! by the closed `KernelFact` type. No string fact id passes between the
//! DSL and the kernel. The old `stat('core/…')` spelling is refused.

use spellkave_dsl::diagnostic_codes::{MF_DSL_KERNEL_FACT_SPELLING, MF_DSL_KERNEL_FACT_SUBJECT};
use spellkave_dsl::{
    evaluate_int_expression, evaluate_predicate_expression, parse_int_expression, parse_predicate,
    DeterministicRng, EvaluationContext, EvaluationError, EvaluationLimits, KernelFact, Op,
    ReadKernelFact, SubjectRef, ValueType,
};

const TERMS: [(&str, KernelFact); 8] = [
    ("world.tick", KernelFact::Tick),
    (
        "actor.dispatch_arg_quantity",
        KernelFact::DispatchArgQuantity,
    ),
    (
        "actor.resolution_roll_modifier",
        KernelFact::ResolutionRollModifier,
    ),
    ("target.distance_to_actor_mm", KernelFact::DistanceToActorMm),
    (
        "actor.distance_to_departed_mm",
        KernelFact::DistanceToDepartedMm,
    ),
    (
        "actor.distance_to_destination_mm",
        KernelFact::DistanceToDestinationMm,
    ),
    ("target.entity_id", KernelFact::EntityId),
    ("target.session_id", KernelFact::SessionId),
];

fn root_op(source: &str) -> (Op, ValueType) {
    let expr = parse_int_expression(source).expect("kernel fact term should parse");
    let root = expr.node(expr.root_node_id).expect("root node");
    (root.op.clone(), root.value_type)
}

#[test]
fn every_term_parses_to_its_kernel_fact() {
    for (source, fact) in TERMS {
        let (op, value_type) = root_op(source);
        assert_eq!(
            op,
            Op::ReadKernelFact(ReadKernelFact { fact }),
            "`{source}`"
        );
        assert_eq!(value_type, ValueType::Int, "`{source}`");
    }
}

#[test]
fn the_term_list_is_the_closed_set() {
    assert_eq!(KernelFact::ALL.len(), TERMS.len());
    for (source, fact) in TERMS {
        assert_eq!(fact.source(), source);
        assert!(KernelFact::ALL.contains(&fact));
    }
}

#[test]
fn each_fact_names_its_subject() {
    assert_eq!(KernelFact::Tick.subject(), SubjectRef::World);
    assert_eq!(KernelFact::DispatchArgQuantity.subject(), SubjectRef::Actor);
    assert_eq!(KernelFact::DistanceToActorMm.subject(), SubjectRef::Target);
    assert_eq!(KernelFact::EntityId.subject(), SubjectRef::Target);
}

#[test]
fn the_old_stat_spelling_is_refused_with_the_new_term() {
    for (source, fact) in TERMS {
        let subject = source.split('.').next().unwrap();
        let old = format!("{subject}.stat('core/{}') >= 0", fact.term());
        let failure = parse_predicate(&old).expect_err("old spelling must be refused");
        let diagnostic = &failure.diagnostics[0];
        assert_eq!(diagnostic.code, MF_DSL_KERNEL_FACT_SPELLING, "`{old}`");
        assert!(
            diagnostic.message.contains(source),
            "the diagnostic for `{old}` names `{source}`: {}",
            diagnostic.message
        );
    }
    let failure = parse_predicate("actor.effective('core/dispatch_arg_quantity') >= 1")
        .expect_err("old spelling through effective must be refused");
    assert_eq!(failure.diagnostics[0].code, MF_DSL_KERNEL_FACT_SPELLING);
}

#[test]
fn a_term_on_another_subject_is_refused() {
    for source in [
        "actor.entity_id",
        "target.tick",
        "world.dispatch_arg_quantity",
    ] {
        let failure = parse_int_expression(source).expect_err("wrong subject must be refused");
        assert_eq!(
            failure.diagnostics[0].code, MF_DSL_KERNEL_FACT_SUBJECT,
            "`{source}`"
        );
    }
}

#[test]
fn the_evaluator_reads_the_pushed_fact() {
    let expr = parse_predicate("actor.dispatch_arg_quantity >= 3 && world.tick == 7")
        .expect("predicate should parse");
    let mut facts = EvaluationContext::default();
    facts.set_kernel_fact(KernelFact::DispatchArgQuantity, 3);
    facts.set_kernel_fact(KernelFact::Tick, 6);
    facts.set_kernel_fact(KernelFact::Tick, 7);
    let mut rng = DeterministicRng::new(vec![]);
    let open = evaluate_predicate_expression(&expr, &facts, &mut rng, EvaluationLimits::default())
        .expect("present facts evaluate");
    assert!(open, "the last value set for a fact wins");
}

#[test]
fn an_absent_fact_is_an_unknown_field_never_zero() {
    let expr = parse_int_expression("-actor.dispatch_arg_quantity").expect("parses");
    let facts = EvaluationContext::default();
    let mut rng = DeterministicRng::new(vec![]);
    let result = evaluate_int_expression(&expr, &facts, &mut rng, EvaluationLimits::default());
    assert_eq!(
        result,
        Err(EvaluationError::UnknownField {
            subject: SubjectRef::Actor,
            field_id: "dispatch_arg_quantity".into(),
        })
    );
}

#[test]
fn an_authored_int_field_with_the_old_id_does_not_answer_a_term() {
    let expr = parse_int_expression("target.entity_id").expect("parses");
    let mut facts = EvaluationContext::default();
    facts.int_fields.push(spellkave_dsl::SubjectIntFact {
        subject: SubjectRef::Target,
        field_id: "core/entity_id".into(),
        value: 5,
    });
    let mut rng = DeterministicRng::new(vec![]);
    let result = evaluate_int_expression(&expr, &facts, &mut rng, EvaluationLimits::default());
    assert!(
        matches!(result, Err(EvaluationError::UnknownField { .. })),
        "only the kernel fact answers a term: {result:?}"
    );
}

#[test]
fn placement_predicates_read_exclusively_the_classified_target() {
    use spellkave_dsl::TargetPlacement::{Contained, Grounded, Owned};
    let cases = [
        ("grounded", Grounded),
        ("owned", Owned),
        ("contained", Contained),
    ];
    for (term, expected) in cases {
        let source = format!("target.{term}");
        let expr = parse_predicate(&source).unwrap();
        let root = expr.node(expr.root_node_id).unwrap();
        assert_eq!(root.op, Op::ReadTargetPlacement(expected));
        assert_eq!(root.value_type, ValueType::Bool);
        let mut ctx = EvaluationContext::default();
        ctx.niches.push(spellkave_dsl::SubjectIdFact {
            subject: SubjectRef::Target,
            id: format!("core/{term}"),
        });
        ctx.bool_fields.push(spellkave_dsl::SubjectBoolFact {
            subject: SubjectRef::Target,
            field_id: format!("core/{term}"),
            value: true,
        });
        let eval = |ctx: &EvaluationContext| {
            evaluate_predicate_expression(
                &expr,
                ctx,
                &mut DeterministicRng::new(vec![]),
                EvaluationLimits::default(),
            )
        };
        assert!(matches!(
            eval(&ctx),
            Err(EvaluationError::UnknownField { .. })
        ));
        for (_, actual) in cases {
            ctx.target_placement = Some(actual);
            assert_eq!(eval(&ctx), Ok(expected == actual));
        }
        assert!(parse_int_expression(&format!("1 + {source}")).is_err());
        assert_eq!(
            parse_predicate(&format!("actor.{term}"))
                .unwrap_err()
                .diagnostics[0]
                .code,
            MF_DSL_KERNEL_FACT_SUBJECT
        );
        for method in ["has_niche", "state"] {
            let old = format!("target.{method}('core/{term}') == false");
            let diag = &parse_predicate(&old).unwrap_err().diagnostics[0];
            assert_eq!(diag.code, MF_DSL_KERNEL_FACT_SPELLING);
            assert!(diag.message.contains(&source));
            assert!(parse_predicate(&format!("target.{method}('bundle/{term}')")).is_ok());
        }
    }
}

#[test]
fn retired_actor_capability_names_the_target_placement_replacement() {
    let source = "actor.has_capability('core/owned')";
    let error = parse_predicate(source).unwrap_err();
    let diag = &error.diagnostics[0];
    assert_eq!(diag.code, MF_DSL_KERNEL_FACT_SPELLING);
    assert!(diag.message.contains(source));
    assert!(diag.message.contains("target.owned"));
    assert!(parse_predicate("actor.has_capability('bundle/owned')").is_ok());
    assert!(parse_predicate("target.has_capability('core/owned')").is_ok());
}

#[test]
fn misplaced_placement_in_integer_expression_names_the_written_subject() {
    let read = "actor.equipped_item('off_hand').owned";
    let error = parse_int_expression(&format!("1 + {read}")).unwrap_err();
    let diag = &error.diagnostics[0];
    assert_eq!(diag.code, MF_DSL_KERNEL_FACT_SUBJECT);
    assert!(diag.message.contains(read));
    assert!(diag.message.contains("target.owned"));
}
