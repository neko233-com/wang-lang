# Module-private fields / 模块私有字段

Ordinary concrete classes may explicitly hide a field from other source
modules. The modifier is contextual and is independent of naming case.

```wang
pub class Credential {
    private secret: int32;
    private readonly serial: int32;
    visible: int32;
}

pub fn Create(value: int32) -> Credential {
    return new Credential { secret: value, serial: 17, visible: 3 };
}

pub fn Inspect(value: Credential) -> int32 {
    return value.secret + value.serial;
}
```

Importers may call `Create` and `Inspect`, use public methods and read/write
`visible`. They cannot construct a private-bearing class directly or
read/write either private field. The class's own method, ordinary concrete
same-module sibling methods and free functions can access private fields.
`readonly` still prohibits ordinary reassignment after construction.
A declaration such as `private: int32;` instead declares a **public** field
named `private`. Lowercase public fields are unchanged.

- Scope: concrete non-generic ordinary class declarations; no new private
  value-record, generic-class, persisted `@WangSchema`/`@WangRecord` or
  global initializer privilege. Persisted/generic sibling class methods do
  not gain an unproved private-field authority.
- Public field metadata (`Reflect.Fields`, `Reflect.FieldType`,
  `Reflect.FieldAnnotations`, `Reflect.FieldGet`) omits private slots.
  Literal reflected writes and reflected construction of a private-bearing
  class are rejected; a dynamic reflected write to a private field returns
  false in supported VM/WBC paths. Native dynamic field-name restrictions
  remain unchanged (Mac supported refusal, Win64 literal-only).
  Dynamic `Reflect.New` remains outside the native existing literal-only
  lane; source VM/WBC refuse the private-bearing class.
- `@WangSymbol` continues to represent explicitly public members only.
  `wang ast --json` retains field visibility as `private: true/false` for
  source navigation and Agent tooling. `wang explain E_PRIVATE_FIELD_SCOPE`
  provides the corresponding guidance.
- Privacy is encapsulation, not secrecy, encryption or authenticity.
  Source definitions, explicitly authored getters/serialization and raw
  archive metadata are not confidential. An arbitrary rewritten unsigned
  image is not a trusted signed publisher.

## WBC contract

New WBC images using these fields carry required section 22
(`wang.private-field.module/1`). The canonical reserved TypeDef name
commits the exact module ID/path, display class name and private field
indices, bound by the ordinary verified layout hash. Same-module ordinary
sibling types carry the same qualified provenance, without changing their
public fields or display names. The required section derives rows from
the checked image and verified Program mirror rather than supplying an
independent mutable permission list. Old readers fail closed on the new
section; unrelated existing public-only images do not emit it.

Actual GetField/SetField/NewObj checks use the executing method code index,
the proven owner module, exact receiver's immutable pinned ObjectCell tag,
and field owner handle. A forged public field handle with the same name
cannot read a private-bearing object; foreign/untagged private receivers
and external constructed private-bearing classes are refused. Dynamic
reflection consults the same runtime nominal metadata, not only the
compiled constructor table. This does not add a general WBC readonly
verification contract for arbitrary forged instructions within the exact
declaring module.

## 中文说明

`private` 是明确的模块级封装修饰符，而不是按名称大小写推断。
支持普通具体 class，其他模块只能通过公开工厂和业务接口访问；
公开反射不会列出私有字段，也不能借此构造或写入私有槽位。WBC
通过实际方法所属模块、字段所属类型和固定镜像的对象身份核对权限。
旧的公开字段及 `private` 作为普通字段名的用法均保持不变。
泛型/值结构/持久 schema 目前不扩大私有字段契约，安全边界不能
外推为加密或可信签名。

## Evidence

Focused `private_field_boundary` core tests cover exact legal cross-module
use, same-module sibling access, denied read/write/construction/reflection,
legacy public-only archive, contextual AST/formatter and stable-symbol
shape, forged same-spelling foreign public field, forged private Get/Set/New,
forged method module and missing/rehashed provenance section. The matching
`tests/PrivateFieldBoundary.test.wang` checks real strict ownership and
source VM, WBC and native (current macOS). No platform-wide or full language
signoff follows from this scoped gate.

Exact focused Mac receipt (Wang 1.0.10 compiler SHA-256
`f8c5daa1757346a36f697b7c3f73bfe9a8284be9930397fc53f743970bb11e94`):
core private field 8/8, adjacent stable-symbol shape 1/1; strict ownership
0 diagnostics; source VM 3/3, WBC 3/3 (unsupported 0), native 3/3
(unsupported 0); actual AST field declaration visibility and registered
`wang explain` verified. The live forged dynamic constructor changes the
table and runtime target alias and is rejected with E_PRIVATE_FIELD_SCOPE.
No Linux/Windows/iOS/Android execution inferred. Formatter roundtrip
supports contextual syntax; external highlighter/tree-sitter registrations
are separate repositories and were not altered in this stage.
