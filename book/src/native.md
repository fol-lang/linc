# Native evidence

Enable `native-inspection` for LINC's GNU SysV64 Linux ELF and Cortex-M4
base AAPCS profiles. Linux accepts ELF relocatable objects, static archives,
and shared libraries. Cortex-M accepts relocatables and static archives.
Neither profile infers support for Mach-O, COFF/import libraries, or frameworks.

## Authoritative operation

First call bounded `CertificationToolchain::observe`; its compiler identity is
the compiler fact used to construct the PARC target. Construct an
`AnalysisRequest` from the complete PARC closure, strict compile-only policy,
and exact-path `NativeInput` values. Then call `NativeAnalyzer::certify`.
Production callers do not provide probes, layouts, callable shapes, or
declaration evidence. `NativeAnalyzer::analyze` remains a lower-level boundary
for advanced evidence producers.

The analyzer:

1. resolves and inspects every provider without ambient loader lookup;
2. renders a header-free translation unit from the checked PARC closure;
3. re-observes the compiler and decodes compiler-produced layout facts;
4. derives and independently revalidates x86-64 SysV or Cortex-M base AAPCS
   callable classification, bound to compiler-lowered witness functions;
5. constructs the durable schema-v2 package; and
6. returns only after `ValidatedLinkAnalysis::try_new` succeeds.

This prevents downstream generators from constructing apparently valid native
packages from uninspected or partially checked facts.

## Inspection and resolution

Inspection records the canonical path and digest, artifact kind and format,
machine/architecture, pointer width, endianness, requested and observed target,
parser identity, raw and normalized symbol spellings, direction, kind,
binding, visibility, decoration, version, size/address/section/member, and
ordered dynamic dependencies.

For `thumbv7em-unknown-none-eabi`, the resolver accepts little-endian ARM
EABI5 relocatable objects and static archives. Every archive member must
declare file-scope Thumb v7E-M attributes compatible with Cortex-M4/M4F
and base AAPCS. VFP instructions in a softfp object are permitted; VFP
argument registers are not. Missing or malformed public attributes do not
establish compatibility.

The Cortex-M certifier invokes GCC in GNU C17, freestanding mode, with
its bundled include paths disabled. It decodes the compiler's ELF32
record measurements and verifies a real Thumb call relocation for each
owned callable witness. The base PCS fingerprint binds the declared
callee's hidden result pointer, core registers and incoming stack locations.
The strict validator independently recomputes those locations from the
checked source closure and measured layouts. Variadic and complex callables,
by-value records with explicitly adjusted alignment, and enums lacking
matching provider ABI evidence are not certified.

Resolution preserves native-input order, repetition, groups, and object
placement. Exact-path mode can bind a transitive `DT_NEEDED` name only to an
already explicit provider identity (canonical filename, explicit alias, or
`DT_SONAME`); it never performs ambient lookup. Search mode consults only the
declared roots, chooses the configured static/dynamic kind before checking
same-name ambiguity, and rejects the same candidate name found in distinct
roots. Dependency providers must follow their parent without reordering the
explicit plan.

ELF versioned symbols, local/hidden/imported symbols, duplicate providers, and
weak providers retain distinct evidence. Strict analysis rejects local,
hidden, imported, ambiguous, or policy-forbidden weak providers rather than
guessing.

## ABI probes

`ProbeRunner` renders only checked include names and explicit source, invokes
the compiler and optional runner using direct argument vectors, clears the
inherited environment, and records compiler executable identity, arguments,
sysroot, target, source fingerprint, execution policy, and exact subject
outcomes.

Probe files live in a secure temporary directory under an absolute caller-owned
parent. The Linux lane bounds wall time, captured output, and file reads and
kills/reaps the invocation process group when a limit is exceeded. A child that
keeps inherited output pipes open is rejected. Foreign targets use compile-only
evidence unless an explicit absolute runner is supplied. Contract
memory/process-count values are recorded but are not described as a portable OS
sandbox.

## Verification

`make test-native` builds real ELF fixtures and exercises successful and
negative inspection, resolution, symbol, ABI, stale-evidence, probe-bound, and
cross-target cases. `make verify` also runs feature, schema, package-consumer,
documentation, and frozen-corpus gates.

`LINC_TEST_ARM_CC=/path/to/arm-none-eabi-gcc make test-native-arm` uses the
adjacent ARM tools and a native C compiler to compare soft, softfp, hard,
other ARM, host, and mixed-archive providers. It also checks GCC record
measurements and exact callable evidence for composite returns, stack
padding, register pairs, compact records, and callbacks.
