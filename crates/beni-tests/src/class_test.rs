use crate::support::{open_mrb, pending_exception, same_object, Is};
use beni::prelude::*;
use beni::TryConvert;
use beni::{
    Error, ExceptionClass, FromValue, IntoId, IntoValue, Module, Mrb, Object, RClass, Value,
};

/// Registration target returning a fixed Integer for the trait
/// tests below.
fn answer_seven(_mrb: &Mrb, _self: Value) -> i32 {
    7
}

fn answer_nine(_mrb: &Mrb, _self: Value) -> i32 {
    9
}

#[test]
fn symbol_key_reaches_the_same_definition_as_the_name() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    // Defining with an already-interned Symbol must reach the same
    // definition path as a name key: the class is then fetchable by
    // its plain name, and a method registered under a Symbol key is
    // callable.
    let name = beni::Symbol::new(&mrb, "BeniSymKeyed").expect("the name interns");
    let class = mrb
        .define_class(name, object)
        .expect("defining the class under a Symbol key must succeed");
    class
        .define_method(
            &mrb,
            beni::Symbol::new(&mrb, "answer").expect("the name interns"),
            beni::method!(answer_seven, 0),
        )
        .expect("registering a method under a Symbol key must succeed");
    class
        .const_set(
            &mrb,
            beni::Symbol::new(&mrb, "ANSWER").expect("the name interns"),
            7i32.into_value(&mrb),
        )
        .expect("binding a constant under a Symbol key must succeed");

    // Fetch by Symbol key resolves to the class defined above.
    let fetched = mrb
        .class_get(beni::Symbol::new(&mrb, "BeniSymKeyed").expect("the name interns"))
        .expect("fetching by a Symbol key must reach the defined class");
    assert_eq!(fetched.name(&mrb), "BeniSymKeyed");

    // The method and constant keyed by Symbol read back through the
    // equivalent name — both keys resolve to the same interned sym.
    let receiver = fetched
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let got = receiver
        .funcall(&mrb, c"answer", ())
        .expect("the Symbol-keyed method must be callable by name");
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 7);

    let const_val: Value = fetched
        .const_get(&mrb, mrb.intern(b"ANSWER").expect("the name interns"))
        .expect("the Symbol-keyed constant must read by name");
    assert_eq!(i64::try_convert(const_val, &mrb).expect("an Integer"), 7);
}

#[test]
fn symbol_key_and_name_key_are_interchangeable_for_lookup() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    // A class defined by name is fetchable by Symbol, and one defined
    // by Symbol is fetchable by name — the two key forms are
    // interchangeable because both resolve to the same interned sym.
    mrb.define_class(c"BeniByName", object)
        .expect("defining by name must succeed");
    let by_sym = mrb
        .class_get(beni::Symbol::new(&mrb, "BeniByName").expect("the name interns"))
        .expect("a name-defined class is fetchable by Symbol key");
    assert_eq!(by_sym.name(&mrb), "BeniByName");
}

#[test]
fn symbol_key_registers_private_singleton_and_module_function() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    // Each registration variant routes its Symbol key through the
    // matching `_id` C function; a method registered under a Symbol
    // is then reachable, proving the key reached the definition.
    let class = mrb
        .define_class(c"BeniSymVariants", object)
        .expect("defining the class must succeed");
    class
        .define_private_method(
            &mrb,
            beni::Symbol::new(&mrb, "secret").expect("the name interns"),
            beni::method!(answer_seven, 0),
        )
        .expect("registering the private method under a Symbol key must succeed");
    class
        .define_singleton_method(
            &mrb,
            beni::Symbol::new(&mrb, "klass_answer").expect("the name interns"),
            beni::method!(answer_nine, 0),
        )
        .expect("registering the singleton method under a Symbol key must succeed");

    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    // funcall bypasses visibility, reaching the private body.
    let private = receiver
        .funcall(&mrb, c"secret", ())
        .expect("the Symbol-keyed private method must be reachable via funcall");
    assert_eq!(i64::try_convert(private, &mrb).expect("an Integer"), 7);
    let singleton = class
        .as_value()
        .funcall(&mrb, c"klass_answer", ())
        .expect("the Symbol-keyed singleton method must be callable");
    assert_eq!(i64::try_convert(singleton, &mrb).expect("an Integer"), 9);

    let module = mrb
        .define_module(c"BeniSymModFn")
        .expect("defining the module must succeed");
    module
        .define_module_function(
            &mrb,
            beni::Symbol::new(&mrb, "mod_seven").expect("the name interns"),
            beni::method!(answer_seven, 0),
        )
        .expect("registering the module function under a Symbol key must succeed");

    // The module function is callable as a singleton on the module
    // object — the consumer-visible end of the Symbol-keyed
    // registration.
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"sym_modfn.rb");
    let got = cxt
        .load_nstring(b"BeniSymModFn.mod_seven")
        .expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "calling the Symbol-keyed module function must not raise: {}",
        pending_exception(&mrb).to_string(&mrb)
    );
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 7);
}

#[test]
fn nested_definition_accepts_a_symbol_key() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    // The namespaced Module-trait define/get also accept a Symbol key.
    let outer = mrb
        .define_module(beni::Symbol::new(&mrb, "BeniSymNs").expect("the name interns"))
        .expect("defining the module under a Symbol key must succeed");
    let nested = outer
        .define_class(
            &mrb,
            beni::Symbol::new(&mrb, "Inner").expect("the name interns"),
            object,
        )
        .expect("defining the nested class under a Symbol key must succeed");
    assert_eq!(nested.name(&mrb), "BeniSymNs::Inner");

    let fetched = outer
        .class_get(
            &mrb,
            beni::Symbol::new(&mrb, "Inner").expect("the name interns"),
        )
        .expect("fetching the nested class under a Symbol key must succeed");
    assert_eq!(fetched.name(&mrb), "BeniSymNs::Inner");
}

#[test]
fn define_class_surfaces_mruby_rejection_as_err() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let base = mrb
        .define_class(c"BeniErrBase", object)
        .expect("defining the base class must succeed");
    mrb.define_class(c"BeniErrChild", base)
        .expect("defining the child class must succeed");

    // Redefining with a different superclass is the documented
    // E_TYPE_ERROR rejection (vendored src/class.c superclass
    // mismatch) — it must surface as Err, not a longjmp.
    let err = mrb
        .define_class(c"BeniErrChild", object)
        .expect_err("superclass mismatch must surface as Err");
    assert!(matches!(err, Error::Exception(_)));
    assert!(
        err.message(&mrb).contains("superclass mismatch"),
        "unexpected rejection message: {}",
        err.message(&mrb)
    );
}

#[test]
fn class_get_surfaces_name_error_for_missing_class() {
    let mrb = open_mrb();

    // mruby raises NameError for a missing constant (vendored
    // src/class.c documents the lookup contract) — the typed
    // lookup must catch it instead of long-jumping.
    let err = mrb
        .class_get(c"BeniNoSuchClass")
        .expect_err("missing class must surface as Err");
    assert!(
        err.message(&mrb).contains("BeniNoSuchClass"),
        "the NameError must name the missing constant: {}",
        err.message(&mrb)
    );
}

#[test]
fn module_get_fetches_a_nested_module_by_either_key() {
    let mrb = open_mrb();

    // The namespaced module lookup mirrors the nested class_get:
    // a name key and a Symbol key both route through
    // `mrb_module_get_under_id` and resolve to the same module.
    let outer = mrb
        .define_module(c"BeniModNs")
        .expect("defining the outer module must succeed");
    let nested = outer
        .define_module(&mrb, c"Inner")
        .expect("defining the nested module must succeed");
    assert_eq!(nested.path(&mrb).as_deref(), Some("BeniModNs::Inner"));

    let by_name = outer
        .module_get(&mrb, c"Inner")
        .expect("fetching the nested module by name must succeed");
    let by_sym = outer
        .module_get(
            &mrb,
            beni::Symbol::new(&mrb, "Inner").expect("the name interns"),
        )
        .expect("fetching the nested module by Symbol key must succeed");
    assert_eq!(by_name.path(&mrb).as_deref(), Some("BeniModNs::Inner"));
    assert!(same_object(&mrb, by_name, by_sym));
}

#[test]
fn module_get_surfaces_err_for_missing_and_non_module() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let outer = mrb
        .define_module(c"BeniModNsErr")
        .expect("defining the outer module must succeed");

    // mruby raises NameError for a missing constant — caught into
    // Err instead of long-jumping.
    let missing = outer
        .module_get(&mrb, c"BeniNoSuchModule")
        .expect_err("a missing nested module must surface as Err");
    assert!(matches!(missing, Error::Exception(_)));

    // A nested class is not a module: mruby raises TypeError, also
    // surfaced as Err.
    outer
        .define_class(&mrb, c"NotAModule", object)
        .expect("defining the nested class must succeed");
    let not_module = outer
        .module_get(&mrb, c"NotAModule")
        .expect_err("a non-module constant must surface as Err");
    assert!(matches!(not_module, Error::Exception(_)));
}

#[test]
fn const_defined_at_returns_a_total_bool_within_a_namespace() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let outer = mrb
        .define_module(c"BeniDefinedNs")
        .expect("defining the outer module must succeed");
    outer
        .define_class(&mrb, c"Inner", object)
        .expect("defining the nested class must succeed");

    // A defined nested name reads `true` by name and by Symbol key.
    assert!(outer.const_defined_at(&mrb, c"Inner"));
    assert!(outer.const_defined_at(
        &mrb,
        beni::Symbol::new(&mrb, "Inner").expect("the name interns")
    ));

    // An undefined nested name reads `false` instead of raising — the
    // predicate is total.
    assert!(!outer.const_defined_at(&mrb, c"NoSuchInner"));
    assert!(
        pending_exception(&mrb).is_nil(),
        "the predicate must not raise"
    );
}

#[test]
fn new_instance_surfaces_a_raising_initialize_as_err() {
    let mrb = open_mrb();
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"new_instance_test.rb");

    cxt.load_nstring::<beni::Value>(b"class BeniBoomInit; def initialize; raise 'no'; end; end")
        .expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "defining the class must not raise"
    );

    // Constructing runs the raising initialize — surfaced as Err
    // instead of long-jumping across the call.
    let class = mrb
        .class_get(c"BeniBoomInit")
        .expect("the class is defined");
    assert!(matches!(
        class.new_instance(&mrb, ()),
        Err(Error::Exception(_))
    ));
}

#[test]
fn registering_onto_a_frozen_class_surfaces_as_err() {
    let mrb = open_mrb();
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_reg.rb");

    // The handle still resolves once the class is frozen, but
    // registering onto it raises FrozenError — caught into Err the
    // same way the other definition rejections are.
    cxt.load_nstring::<beni::Value>(b"class BeniFrozenReg; end; BeniFrozenReg.freeze")
        .expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "defining and freezing must not raise"
    );
    let class = mrb
        .class_get(c"BeniFrozenReg")
        .expect("the class is defined");

    assert!(matches!(
        class.define_method(&mrb, c"m", beni::method!(answer_seven, 0)),
        Err(Error::Exception(_))
    ));
}

#[test]
fn private_method_rejects_public_dispatch_but_is_attached() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let class = mrb
        .define_class(c"BeniPrivate", object)
        .expect("defining the class must succeed");
    class
        .define_private_method(&mrb, c"secret", beni::method!(answer_seven, 0))
        .expect("registering the private method must succeed");
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");

    // VM-dispatched code with an explicit receiver must observe
    // the visibility (the funcall path bypasses it by design):
    // OP_SEND raises NoMethodError for a private method.
    // SAFETY: `mrb` is alive; the code literal is NUL-terminated.
    // `mrb_load_string` absorbs the raise into `mrb->exc`.
    let _ = unsafe { beni::sys::mrb_load_string(mrb.as_ptr(), c"BeniPrivate.new.secret".as_ptr()) };
    let exc = pending_exception(&mrb);
    assert!(
        !exc.is_nil(),
        "public dispatch of a private method must raise"
    );
    let message = Error::Exception(exc).message(&mrb);
    assert!(
        message.contains("private"),
        "the NoMethodError must name the visibility: {message}"
    );
    // SAFETY: `mrb` is alive; the raw load left its exception pending.
    unsafe { beni::sys::mrb_clear_error(mrb.as_ptr()) };

    // mrb_funcall bypasses visibility, confirming the body is
    // attached and runs.
    let got = receiver
        .funcall(&mrb, c"secret", ())
        .expect("funcall dispatch must reach the private body");
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 7);
}

#[test]
fn define_alias_keys_both_names_as_symbol_or_name() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let class = mrb
        .define_class(c"BeniAliasKeyed", object)
        .expect("defining the class must succeed");
    class
        .define_method(&mrb, c"answer", beni::method!(answer_seven, 0))
        .expect("registering the original method must succeed");

    // Both names accept a symbol-or-name key independently: alias once
    // with a Symbol new-name against a name old-name, and once with both
    // as name keys. Each alias must reach the same body as the original.
    class
        .define_alias(
            &mrb,
            beni::Symbol::new(&mrb, "by_sym").expect("the name interns"),
            c"answer",
        )
        .expect("aliasing under a Symbol new-name key must succeed");
    class
        .define_alias(&mrb, c"by_name", c"answer")
        .expect("aliasing under a name key must succeed");

    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let original = receiver
        .funcall(&mrb, c"answer", ())
        .expect("the original method must be callable");
    let by_sym = receiver
        .funcall(&mrb, c"by_sym", ())
        .expect("the Symbol-keyed alias must be callable");
    let by_name = receiver
        .funcall(&mrb, c"by_name", ())
        .expect("the name-keyed alias must be callable");
    assert_eq!(i64::try_convert(original, &mrb).expect("an Integer"), 7);
    assert_eq!(i64::try_convert(by_sym, &mrb).expect("an Integer"), 7);
    assert_eq!(i64::try_convert(by_name, &mrb).expect("an Integer"), 7);
}

#[test]
fn module_and_object_traits_register_methods() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    // Module trait: nested definition + instance-method
    // registration, exercised end-to-end through a Ruby call.
    let outer = mrb
        .define_module(c"BeniTrait")
        .expect("defining the module must succeed");
    let class = outer
        .define_class(&mrb, c"Widget", object)
        .expect("defining the nested class must succeed");
    assert_eq!(class.name(&mrb), "BeniTrait::Widget");

    class
        .define_method(&mrb, c"answer", beni::method!(answer_seven, 0))
        .expect("registering the instance method must succeed");
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let got = receiver
        .funcall(&mrb, c"answer", ())
        .expect("the registered method must not raise");
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 7);

    // Object trait: singleton registration on the class handle,
    // invoked through the reified class value.
    class
        .define_singleton_method(&mrb, c"class_answer", beni::method!(answer_nine, 0))
        .expect("registering the singleton method must succeed");
    let class_value = class.as_value();
    let got = class_value
        .funcall(&mrb, c"class_answer", ())
        .expect("the registered class method must not raise");
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 9);

    // Lookup round-trip through the trait.
    let fetched = outer
        .class_get(&mrb, c"Widget")
        .expect("fetching the nested class must succeed");
    assert_eq!(fetched.name(&mrb), "BeniTrait::Widget");
}

#[test]
fn define_module_function_attaches_to_module_and_includers() {
    let mrb = open_mrb();

    let module = mrb
        .define_module(c"BeniModFn")
        .expect("defining the module must succeed");
    module
        .define_module_function(&mrb, c"seven", beni::method!(answer_seven, 0))
        .expect("registering the module function must succeed");

    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"modfn_test.rb");

    // Callable directly on the module object — the singleton form.
    let direct = cxt
        .load_nstring(b"BeniModFn.seven")
        .expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "calling the module function must not raise: {}",
        pending_exception(&mrb).to_string(&mrb)
    );
    assert_eq!(i64::try_convert(direct, &mrb).expect("an Integer"), 7);

    // Callable as a bare private helper inside a class that mixes the
    // module in — the private-instance form.
    let included = cxt
        .load_nstring(
            b"class BeniModUser; include BeniModFn; def go; seven; end; end; BeniModUser.new.go",
        )
        .expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "calling the mixed-in private form must not raise: {}",
        pending_exception(&mrb).to_string(&mrb)
    );
    assert_eq!(i64::try_convert(included, &mrb).expect("an Integer"), 7);
}

#[test]
fn module_function_instance_form_is_private() {
    let mrb = open_mrb();

    let module = mrb
        .define_module(c"BeniModFnPriv")
        .expect("defining the module must succeed");
    module
        .define_module_function(&mrb, c"seven", beni::method!(answer_seven, 0))
        .expect("registering the module function must succeed");

    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"modfn_priv_test.rb");
    cxt.load_nstring::<beni::Value>(b"class BeniModUserPriv; include BeniModFnPriv; end")
        .expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "defining the includer must not raise: {}",
        pending_exception(&mrb).to_string(&mrb)
    );

    // The mixed-in instance form is private: dispatching it with an
    // explicit receiver raises NoMethodError — the visibility half of
    // `module_function` the bare-helper call alone cannot prove.
    let err = cxt
        .load_nstring::<beni::Value>(b"BeniModUserPriv.new.seven")
        .expect_err("explicit-receiver dispatch of the private instance form must raise");
    let message = err.message(&mrb);
    assert!(
        message.contains("private"),
        "the NoMethodError must name the visibility: {message}"
    );
}

#[test]
fn const_set_binds_a_constant_readable_from_ruby() {
    let mrb = open_mrb();
    let module = mrb
        .define_module(c"BeniConstHost")
        .expect("defining the host module must succeed");

    module
        .const_set(&mrb, c"ANSWER", 42i32.into_value(&mrb))
        .expect("binding the constant must succeed");

    // The constant must resolve from plain Ruby source — the
    // consumer-visible end of the binding.
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"const_test.rb");
    let got = cxt
        .load_nstring::<beni::Value>(b"BeniConstHost::ANSWER")
        .expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "reading the constant must not raise: {}",
        pending_exception(&mrb).to_string(&mrb)
    );
    assert!(
        got.is::<beni::Integer>(),
        "the bound constant reads back as Integer"
    );
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 42);
}

#[test]
fn define_alias_binds_a_second_name_for_an_existing_method() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let class = mrb
        .define_class(c"BeniAlias", object)
        .expect("defining the class must succeed");
    class
        .define_method(&mrb, c"answer", beni::method!(answer_seven, 0))
        .expect("registering the original method must succeed");

    class
        .define_alias(&mrb, c"original_answer", c"answer")
        .expect("aliasing an existing method must succeed");

    // The alias resolves to the same body as the original — the
    // consumer-visible point of preserving a method before override.
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let got = receiver
        .funcall(&mrb, c"original_answer", ())
        .expect("the aliased method must not raise");
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 7);
}

#[test]
fn include_module_mixes_in_and_rejects_a_cyclic_include() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let helper = mrb
        .define_module(c"BeniMixin")
        .expect("defining the module must succeed");
    helper
        .define_method(&mrb, c"helped", beni::method!(answer_seven, 0))
        .expect("registering the module method must succeed");

    let class = mrb
        .define_class(c"BeniHost", object)
        .expect("defining the class must succeed");
    class
        .include_module(&mrb, helper)
        .expect("including the module must succeed");

    // An instance of the host now responds to the mixed-in method.
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let got = receiver
        .funcall(&mrb, c"helped", ())
        .expect("the mixed-in method must not raise");
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 7);

    // Including a module into itself is a cyclic include — rejected.
    assert!(helper.include_module(&mrb, helper).is_err());
}

#[test]
fn prepend_module_overrides_the_receiver_and_rejects_a_cyclic_prepend() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let helper = mrb
        .define_module(c"BeniPrependMixin")
        .expect("defining the module must succeed");
    // The module responds to a method the host also defines, plus one only
    // it provides — to prove insert-ahead ancestry and reachability.
    helper
        .define_method(&mrb, c"answer", beni::method!(answer_nine, 0))
        .expect("registering the override must succeed");
    helper
        .define_method(&mrb, c"helped", beni::method!(answer_seven, 0))
        .expect("registering the module method must succeed");

    let class = mrb
        .define_class(c"BeniPrependHost", object)
        .expect("defining the class must succeed");
    class
        .define_method(&mrb, c"answer", beni::method!(answer_seven, 0))
        .expect("registering the host method must succeed");
    class
        .prepend_module(&mrb, helper)
        .expect("prepending the module must succeed");

    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");

    // The prepended module sits ahead of the receiver, so its method wins.
    let overridden = receiver
        .funcall(&mrb, c"answer", ())
        .expect("the overriding method must not raise");
    assert_eq!(i64::try_convert(overridden, &mrb).expect("an Integer"), 9);

    // A method only the prepended module defines is callable.
    let only = receiver
        .funcall(&mrb, c"helped", ())
        .expect("the module-only method must not raise");
    assert_eq!(i64::try_convert(only, &mrb).expect("an Integer"), 7);

    // Prepending a module into itself is a cyclic prepend — rejected.
    assert!(helper.prepend_module(&mrb, helper).is_err());
}

#[test]
fn define_alias_surfaces_name_error_for_missing_original() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let class = mrb
        .define_class(c"BeniAliasMissing", object)
        .expect("defining the class must succeed");

    // mruby raises NameError when the aliased method does not exist
    // (vendored src/class.c mrb_method_search) — it must surface as
    // Err, not a longjmp.
    let err = class
        .define_alias(&mrb, c"shadow", c"no_such_method")
        .expect_err("aliasing a missing method must surface as Err");
    assert!(matches!(err, Error::Exception(_)));
    assert!(
        err.message(&mrb).contains("no_such_method"),
        "the NameError must name the missing method: {}",
        err.message(&mrb)
    );
}

#[test]
fn undef_method_marks_a_method_undefined_on_the_handle() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let class = mrb
        .define_class(c"BeniUndef", object)
        .expect("defining the class must succeed");
    class
        .define_method(&mrb, c"answer", beni::method!(answer_seven, 0))
        .expect("registering the method must succeed");

    // The method responds before undefinition.
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let got = receiver
        .funcall(&mrb, c"answer", ())
        .expect("the defined method must be callable before undefinition");
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 7);

    class
        .undef_method(&mrb, c"answer")
        .expect("undefining a defined method must succeed");

    // After undefinition, VM dispatch raises NoMethodError — the
    // consumer-visible point of marking the name as not defined.
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"undef_test.rb");
    let err = cxt
        .load_nstring::<beni::Value>(b"BeniUndef.new.answer")
        .expect_err("dispatching an undefined method must raise");
    let message = err.message(&mrb);
    assert!(
        message.contains("answer"),
        "the NoMethodError must name the undefined method: {message}"
    );
}

#[test]
fn undef_method_surfaces_name_error_for_absent_method() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let class = mrb
        .define_class(c"BeniUndefMissing", object)
        .expect("defining the class must succeed");

    // The name key routes through the raising `_id` form (the string
    // C function does not raise), so undefining a name absent from the
    // handle and its ancestors surfaces as Err, not a longjmp.
    let err = class
        .undef_method(&mrb, c"no_such_method")
        .expect_err("undefining an absent method must surface as Err");
    assert!(matches!(err, Error::Exception(_)));
    assert!(
        err.message(&mrb).contains("no_such_method"),
        "the NameError must name the absent method: {}",
        err.message(&mrb)
    );
}

#[test]
fn remove_method_strips_a_method_defined_on_the_handle() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let class = mrb
        .define_class(c"BeniRemove", object)
        .expect("defining the class must succeed");
    class
        .define_method(&mrb, c"answer", beni::method!(answer_seven, 0))
        .expect("registering the method must succeed");

    // The method responds before removal.
    let answer = c"answer".into_id(&mrb).expect("the name interns");
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    assert!(
        receiver.respond_to(&mrb, answer),
        "the defined method must respond before removal"
    );

    class
        .remove_method(&mrb, c"answer")
        .expect("removing a defined method must succeed");

    // After removal the definition is gone, so the receiver no longer
    // responds to the name.
    assert!(
        !receiver.respond_to(&mrb, answer),
        "the removed method must no longer respond"
    );
}

#[test]
fn remove_method_surfaces_name_error_for_absent_method() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let class = mrb
        .define_class(c"BeniRemoveMissing", object)
        .expect("defining the class must succeed");

    // Removing a name not defined directly on the handle raises
    // NameError, caught by `protect` into Err rather than a longjmp.
    let err = class
        .remove_method(&mrb, c"no_such_method")
        .expect_err("removing an absent method must surface as Err");
    assert!(matches!(err, Error::Exception(_)));
    assert!(
        err.message(&mrb).contains("no_such_method"),
        "the NameError must name the absent method: {}",
        err.message(&mrb)
    );
}

#[test]
fn undef_singleton_method_marks_a_class_method_undefined() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    let class = mrb
        .define_class(c"BeniUndefClassMethod", object)
        .expect("defining the class must succeed");
    class
        .define_singleton_method(&mrb, c"class_answer", beni::method!(answer_nine, 0))
        .expect("registering the class method must succeed");

    // The class method responds before undefinition.
    let class_value = class.as_value();
    let got = class_value
        .funcall(&mrb, c"class_answer", ())
        .expect("the class method must be callable before undefinition");
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 9);

    class
        .undef_singleton_method(&mrb, c"class_answer")
        .expect("undefining a defined class method must succeed");

    // After undefinition, dispatching the class method raises
    // NoMethodError — the singleton-method form of the contract.
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"undef_class_test.rb");
    cxt.load_nstring::<beni::Value>(b"BeniUndefClassMethod.class_answer")
        .expect_err("dispatching an undefined class method must raise");

    // Undefining an absent class method surfaces as Err.
    let err = class
        .undef_singleton_method(&mrb, c"never_defined")
        .expect_err("undefining an absent class method must surface as Err");
    assert!(matches!(err, Error::Exception(_)));
}

#[test]
fn real_returns_a_real_class_handle_unchanged() {
    let mrb = open_mrb();

    // A real class resolves to itself: the handle a safe lookup
    // hands back is already past any singleton / include link, so
    // `real` returns the same class — same pointer, same name.
    let object = mrb.class_object();
    let resolved = object.real();
    assert!(same_object(&mrb, resolved, object));
    assert_eq!(resolved.name(&mrb), "Object");

    let runtime_error = mrb
        .class_get(c"RuntimeError")
        .expect("RuntimeError is present in every VM");
    assert!(same_object(&mrb, runtime_error.real(), runtime_error));
    assert_eq!(runtime_error.real().name(&mrb), "RuntimeError");
}

#[test]
fn name_survives_a_gc_cycle() {
    let mrb = open_mrb();

    // `name` owns its bytes: mruby builds the name into a GC-managed
    // temporary, so a handle held across a collection — the anonymous
    // case synthesizes a fresh `#<Class:0x..>` string each call — must
    // keep reading correctly rather than dangle into freed storage.
    let object = mrb.class_object();
    let named = object.name(&mrb);
    let anonymous =
        RClass::new(&mrb, object).expect("creating an anonymous class under Object must succeed");
    let synthesized = anonymous.name(&mrb);

    mrb.gc_start();

    assert_eq!(named, "Object");
    assert!(
        synthesized.starts_with("#<Class:"),
        "the synthesized name must survive collection: {synthesized:?}"
    );
    assert_eq!(anonymous.name(&mrb), synthesized);
}

#[test]
fn real_resolves_a_singleton_class_to_its_attached_object_class() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    // A class's singleton class is an SCLASS whose real class is the
    // first user-facing class above it. The metaclass of `Object`
    // descends from `Class`, so resolving it lands on a named real
    // class rather than the `#<Class:...>` singleton form — the
    // normalization a consumer needs after reaching a singleton
    // handle through the raw conversion.
    let target = mrb
        .define_class(c"BeniRealTarget", object)
        .expect("defining the class must succeed");

    // `target.singleton_class` reached through Ruby, downcast to its
    // class pointer through the raw conversion, is a singleton handle.
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"real_sclass.rb");
    let sclass_val = cxt
        .load_nstring(b"BeniRealTarget.singleton_class")
        .expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "reaching the singleton class must not raise: {}",
        pending_exception(&mrb).to_string(&mrb)
    );
    let sclass = RClass::from_value(sclass_val).expect("a singleton class is a class handle");

    // The singleton handle is not itself a real class — its name is
    // the `#<Class:...>` form — but `real` walks past it to a named
    // user-facing class.
    let resolved = sclass.real();
    assert!(!same_object(&mrb, resolved, sclass));
    let name = resolved.name(&mrb);
    assert!(
        !name.starts_with("#<"),
        "real must skip the singleton class, got: {name}"
    );
    let _ = target;
}

#[test]
fn error_new_builds_an_exception_of_the_class_without_raising() {
    let mrb = open_mrb();
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("RuntimeError is present in every VM");

    let err = Error::new(&mrb, runtime_error, "something failed");

    // Building does not raise; the object carries the class and the
    // message verbatim, ready to ride out as the Err.
    assert!(
        pending_exception(&mrb).is_nil(),
        "Error::new must not raise"
    );
    let Error::Exception(exc) = &err else {
        panic!("Error::new builds an exception")
    };
    assert_eq!(exc.classname(&mrb), "RuntimeError");
    assert_eq!(err.message(&mrb), "something failed");
}

#[test]
fn new_str_carries_an_existing_string_value_without_raising() {
    let mrb = open_mrb();
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("RuntimeError is present in every VM");

    // A message the consumer already holds as an RString rides into
    // the exception as-is — the String-valued counterpart of Error::new.
    let message = mrb.str_new(b"already a string").unwrap();
    let exc = runtime_error.new_str(&mrb, message).as_value();

    assert!(pending_exception(&mrb).is_nil(), "new_str must not raise");
    assert_eq!(exc.classname(&mrb), "RuntimeError");
    assert_eq!(Error::Exception(exc).message(&mrb), "already a string");
}

#[test]
fn path_reads_the_qualified_namespace_chain() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    // A nested class reads its full namespace path, not just its leaf
    // name — the consumer-visible point of the path read.
    let outer = mrb
        .define_module(c"BeniPathNs")
        .expect("defining the outer module must succeed");
    let inner = outer
        .define_class(&mrb, c"Inner", object)
        .expect("defining the nested class must succeed");
    assert_eq!(inner.path(&mrb), Some("BeniPathNs::Inner".to_string()));

    // A top-level handle's path is its bare name.
    let top = mrb
        .define_class(c"BeniPathTop", object)
        .expect("defining the top-level class must succeed");
    assert_eq!(top.path(&mrb), Some("BeniPathTop".to_string()));

    // The read is total — it leaves no pending exception behind.
    assert!(pending_exception(&mrb).is_nil(), "path must not raise");
}

#[test]
fn path_yields_none_for_an_anonymous_class() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    // An anonymous class has no place in any namespace, so its path is
    // nothing — distinct from `name`, which synthesizes a stand-in.
    let anon =
        RClass::new(&mrb, object).expect("creating an anonymous class under Object must succeed");
    assert_eq!(anon.path(&mrb), None);
    assert!(pending_exception(&mrb).is_nil(), "path must not raise");
}

#[test]
fn a_constant_name_that_is_not_utf8_reads_lossily_as_magnus_reads_it() {
    let mrb = open_mrb();
    let object = mrb.class_object();
    let class = RClass::new(&mrb, object).expect("an anonymous class creates");
    let name = mrb.intern(b"B\xff").expect("the name interns");
    object
        .const_set(&mrb, name, class)
        .expect("a non-ASCII byte is an identifier character");

    assert_eq!(class.path(&mrb).as_deref(), Some("B\u{FFFD}"));
    assert_eq!(class.name(&mrb), "B\u{FFFD}");
    let instance = class
        .new_instance(&mrb, ())
        .expect("the class instantiates");
    assert_eq!(instance.classname(&mrb), "B\u{FFFD}");
    assert_eq!(instance.inspect(&mrb).get(..3), Some("#<B"));
}

#[test]
fn a_rejected_redefinition_names_a_non_utf8_class_lossily() {
    let mrb = open_mrb();
    let object = mrb.class_object();
    let name = mrb.intern(b"C\xff").expect("the name interns");
    object
        .const_set(&mrb, name, 1i32)
        .expect("a non-ASCII byte is an identifier character");

    let err = mrb
        .define_class(name, object)
        .expect_err("a constant bound to an Integer is no class");
    assert_eq!(err.message(&mrb), "C\u{FFFD} is not a class");
}

#[test]
fn exception_class_registers_methods_through_the_module_trait() {
    let mrb = open_mrb();
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("RuntimeError is present in every VM");
    runtime_error
        .define_method(&mrb, c"beni_code", beni::method!(answer_seven, 0))
        .expect("registering a method on an exception class must succeed");

    let got = runtime_error
        .new_str(&mrb, mrb.str_new("carrying a code".as_bytes()).unwrap())
        .as_value()
        .funcall(&mrb, c"beni_code", ())
        .expect("the registered method must be callable on the exception");
    assert_eq!(i64::try_convert(got, &mrb).expect("an Integer"), 7);
}

/// `result` is a rejected bare allocation carrying `message`.
fn assert_alloc_rejected(mrb: &Mrb, result: Result<Value, Error>, message: &str) {
    let Err(err) = result else {
        panic!("the allocation must be rejected");
    };
    assert_eq!(err.message(mrb), message);
    let Error::Exception(exc) = err else {
        panic!("the rejection must carry an exception, got {err:?}");
    };
    assert_eq!(exc.class(mrb).name(mrb), "TypeError");
}

#[test]
fn obj_alloc_allocates_without_running_initialize() {
    let mrb = open_mrb();
    let class = ruby_class(
        &mrb,
        "class BeniAllocInit; def initialize; @ran = true; end; end; BeniAllocInit",
    );

    let instance = class
        .obj_alloc(&mrb)
        .expect("a plain class allocates its instances");

    assert!(instance.is_instance_of(&mrb, class));
    let ran = instance
        .funcall::<_, _, beni::Value>(
            &mrb,
            c"instance_variable_get",
            [mrb.str_new(b"@ran").unwrap().as_value()],
        )
        .expect("reading the ivar must succeed");
    assert!(ran.is_nil(), "initialize must not have run");
}

#[test]
fn obj_alloc_dispatches_no_ruby_allocate_or_new() {
    let mrb = open_mrb();
    let class = ruby_class(
        &mrb,
        "class BeniAllocGuarded
           def self.allocate; raise 'allocate dispatched'; end
           def self.new(*); raise 'new dispatched'; end
         end
         BeniAllocGuarded",
    );

    let instance = class
        .obj_alloc(&mrb)
        .expect("the allocation must not call the class's own allocate or new");

    assert!(instance.is_instance_of(&mrb, class));
}

#[test]
fn new_instance_runs_initialize_without_dispatching_the_class_new() {
    let mrb = open_mrb();
    let class = ruby_class(
        &mrb,
        "class BeniNewGuarded
           def self.new(*); raise 'new dispatched'; end
           def initialize(v); @v = v; end
         end
         BeniNewGuarded",
    );

    let instance = class
        .new_instance(&mrb, [7.into_value(&mrb)])
        .expect("construction must not call the class's own new");

    let v = instance
        .funcall(
            &mrb,
            c"instance_variable_get",
            [mrb.str_new(b"@v").unwrap().as_value()],
        )
        .expect("reading the ivar must succeed");
    assert_eq!(
        i32::try_convert(v, &mrb).ok(),
        Some(7),
        "initialize must have run"
    );
}

#[test]
fn obj_alloc_rejects_a_singleton_class() {
    let mrb = open_mrb();
    let singleton = mrb
        .class_object()
        .singleton_class(&mrb)
        .expect("Object has a singleton class");

    assert_alloc_rejected(
        &mrb,
        singleton.obj_alloc(&mrb),
        "can't create instance of singleton class",
    );
}

#[test]
fn obj_alloc_rejects_a_class_whose_allocator_is_undefined() {
    let mrb = open_mrb();
    let parent = ruby_class(&mrb, "class BeniAllocUndef; end; BeniAllocUndef");
    parent.undef_default_alloc_func(&mrb);
    let child = mrb
        .define_class(c"BeniAllocUndefChild", parent)
        .expect("defining the subclass must succeed");

    assert_alloc_rejected(
        &mrb,
        parent.obj_alloc(&mrb),
        "allocator undefined for BeniAllocUndef",
    );
    assert_alloc_rejected(
        &mrb,
        child.obj_alloc(&mrb),
        "allocator undefined for BeniAllocUndefChild",
    );
}

#[test]
fn obj_alloc_rejects_a_class_whose_instances_are_immediates() {
    let mrb = open_mrb();
    for name in [c"NilClass", c"TrueClass", c"FalseClass", c"Symbol"] {
        let class = mrb.class_get(name).expect("the class is built in");
        let message = format!(
            "can't create instance of {}",
            name.to_str().expect("the name is UTF-8")
        );

        assert_alloc_rejected(&mrb, class.obj_alloc(&mrb), &message);
    }
}

#[test]
fn exception_class_obj_alloc_returns_an_exception() {
    let mrb = open_mrb();
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("RuntimeError is present in every VM");

    let exception = runtime_error
        .obj_alloc(&mrb)
        .expect("an exception class allocates its instances");

    assert!(exception.is_instance_of(&mrb, runtime_error));
}

#[test]
fn exception_class_reaches_the_class_trait() {
    let mrb = open_mrb();
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("RuntimeError is present in every VM");

    let anonymous = ExceptionClass::new(&mrb, runtime_error)
        .expect("an exception class is always an inheritable superclass");
    let parent = anonymous
        .superclass(&mrb)
        .expect("an anonymous exception class has a parent");
    let exception = anonymous
        .new_instance(&mrb, [mrb.str_new(b"boom").unwrap().as_value()])
        .expect("Exception#initialize accepts a message");

    assert!(same_object(&mrb, parent, runtime_error));
    assert!(anonymous.name(&mrb).starts_with("#<Class:"));
    assert!(exception.is_instance_of(&mrb, anonymous));
    let message = exception
        .funcall(&mrb, c"message", ())
        .expect("an exception returns its message");
    assert_eq!(
        String::try_convert(message, &mrb).ok().as_deref(),
        Some("boom")
    );
}

#[test]
fn exception_class_undefines_its_default_allocator_through_the_class_trait() {
    let mrb = open_mrb();
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("RuntimeError is present in every VM");
    let anonymous = ExceptionClass::new(&mrb, runtime_error)
        .expect("an exception class is always an inheritable superclass");

    anonymous.undef_default_alloc_func(&mrb);

    let Err(err) = anonymous.new_instance(&mrb, ()) else {
        panic!("construction must reject a class without an allocator");
    };
    assert!(err.message(&mrb).contains("allocator undefined"));
    assert!(
        anonymous
            .new_str(&mrb, mrb.str_new(b"still built").unwrap())
            .as_value()
            .is_kind_of(&mrb, runtime_error),
        "building an exception does not go through the allocator"
    );
}

#[test]
fn a_name_key_too_long_to_intern_surfaces_as_the_operations_own_argument_error() {
    let mrb = open_mrb();
    let argument_error = mrb
        .exc_get(c"ArgumentError")
        .expect("ArgumentError is built in");
    let name =
        std::ffi::CString::new(vec![b'a'; u16::MAX as usize]).expect("the name holds no NUL");
    let object = mrb.class_object();

    let errs = [
        mrb.define_module(name.as_c_str())
            .expect_err("a top-level definition must reject the name"),
        object
            .const_set(&mrb, name.as_c_str(), beni::value::qnil().as_value())
            .expect_err("a namespaced definition must reject the name"),
        beni::value::qnil()
            .as_value()
            .funcall::<_, _, beni::Value>(&mrb, name.as_c_str(), ())
            .expect_err("a dispatch must reject the name before looking up a method"),
    ];

    for err in errs {
        assert!(err.is_kind_of(&mrb, argument_error));
    }
}

#[test]
fn const_defined_returns_false_for_a_name_too_long_to_intern() {
    let mrb = open_mrb();
    let name =
        std::ffi::CString::new(vec![b'a'; u16::MAX as usize]).expect("the name holds no NUL");

    assert!(!mrb.class_object().const_defined(&mrb, name.as_c_str()));
    assert!(!mrb.class_object().const_defined_at(&mrb, name.as_c_str()));
}

#[test]
fn a_rust_string_key_reaches_the_same_definition_as_the_c_string_name() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    // A &str key and an owned String key must resolve to the symbol
    // their bytes name, so a definition made under one is reachable
    // under the C-string form of the same name.
    let class = mrb
        .define_class("BeniStrKeyed", object)
        .expect("defining the class under a &str key must succeed");
    class
        .define_method(&mrb, String::from("answer"), beni::method!(answer_seven, 0))
        .expect("registering a method under a String key must succeed");

    assert!(mrb.class_object().const_defined(&mrb, c"BeniStrKeyed"));
    let instance = mrb
        .class_get(c"BeniStrKeyed")
        .expect("the class is fetchable by its C-string name")
        .new_instance(&mrb, ())
        .expect("the class instantiates");
    let returned = instance
        .funcall(&mrb, c"answer", ())
        .expect("the method registered under a String key is callable");
    assert_eq!(i32::try_convert(returned, &mrb).ok(), Some(7));
}

#[test]
fn a_rust_string_key_names_its_bytes_past_an_embedded_nul() {
    let mrb = open_mrb();

    // The two string keys differ exactly here: the C-string form stops
    // at the first NUL, the Rust-string form carries every byte, so the
    // two name different symbols and the binding reaches only one of
    // them. A global takes any name, so the NUL stays in the key.
    mrb.gv_set("$beni\0tail", 1i32.into_value(&mrb))
        .expect("binding under a key with an embedded NUL must succeed");

    let whole = mrb.intern(b"$beni\0tail").expect("the whole name interns");
    let prefix = mrb.intern(b"$beni").expect("the prefix interns");
    assert_eq!(
        i32::try_convert(
            mrb.gv_get::<_, Value>(whole).expect("the global reads"),
            &mrb
        )
        .ok(),
        Some(1)
    );
    assert!(mrb
        .gv_get::<_, Value>(prefix)
        .expect("the global reads")
        .is_nil());
}

/// The class a Ruby expression evaluates to.
fn ruby_class(mrb: &Mrb, source: &str) -> RClass {
    let mut cxt = beni::Ccontext::new(mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"superclass.rb");
    let value = cxt
        .load_nstring(source.as_bytes())
        .expect("the test source must compile and run");
    RClass::from_value(value).expect("the expression returns a class")
}

#[test]
fn superclass_returns_what_class_superclass_returns() {
    let mrb = open_mrb();
    let parent = ruby_class(
        &mrb,
        "module BeniSupIncluded; end; module BeniSupPrepended; end\n\
         class BeniSupParent; end\n\
         class BeniSupChild < BeniSupParent\n\
           include BeniSupIncluded\n\
           prepend BeniSupPrepended\n\
         end\n\
         BeniSupParent",
    );
    let child = mrb
        .class_get(c"BeniSupChild")
        .expect("the child class is defined");

    // The modules included and prepended into the child sit on its
    // chain as include classes; the read passes over both.
    let read = child.superclass(&mrb).expect("the child has a superclass");
    assert!(same_object(&mrb, read, parent));
    assert!(same_object(
        &mrb,
        read,
        ruby_class(&mrb, "BeniSupChild.superclass")
    ));

    let anonymous = RClass::new(&mrb, child).expect("creating an anonymous subclass must succeed");
    let read = anonymous
        .superclass(&mrb)
        .expect("the anonymous class has a superclass");
    assert!(same_object(&mrb, read, child));

    let singleton = child
        .singleton_class(&mrb)
        .expect("a class has a singleton class");
    let read = singleton
        .superclass(&mrb)
        .expect("a singleton class has a superclass");
    assert!(same_object(
        &mrb,
        read,
        ruby_class(&mrb, "BeniSupChild.singleton_class.superclass")
    ));

    let object = mrb.class_object();
    let read = object.superclass(&mrb).expect("Object has a superclass");
    assert_eq!(read.name(&mrb), "BasicObject");
}

#[test]
fn superclass_returns_none_for_basic_object() {
    let mrb = open_mrb();
    let basic_object = mrb
        .class_get(c"BasicObject")
        .expect("BasicObject is present in every VM");

    assert!(basic_object.superclass(&mrb).is_none());
}
