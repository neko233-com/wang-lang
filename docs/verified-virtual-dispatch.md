# Verified virtual dispatch / 已验证接口虚分发

This stage strengthens WBC execution of the existing checked ordinary
class/interface model. It does not add inheritance syntax or change the
native object ABI.

- Each concrete class declares nominal interface edges by exact image
  TypeHandle. An edge to a class, duplicate interface, or synthetic module
  owner is refused. Interface method declarations are unique and have no
  implementation code; concrete method names are unique per exact owner.
- Interface declaration and implementation signatures must match their
  exact encoded argument/result TypeRef and ABI, including scalar width,
  signedness, reference nominal handle and receiver carrier. Concrete
  code (when present) must belong to one method and have its exact
  register signature. A complete WBC build still rejects any unresolved
  executable method; an explicitly incomplete hybrid build is not a
  completed executable.
- New compiler-produced virtual methods carry the verified flag and
  required WBC section 24, `wang.verified-virtual/1`. Its rows derive from
  checked method/owner/code and TypeRef data plus verified Program
  mirrors and exact class/interface method mapping. The loader verifies
  the marker and precomputes the (class handle, interface method handle)
  dispatch map. It does not choose a concrete method by unqualified
  display spelling. Older readers fail closed on the required section.
- Actual new CallVirtual requires a live ObjectCell with the immutable
  nominal tag for the current pinned image. Non-object, stale/foreign,
  untagged and nonimplementing class receivers are refused. Known
  non-erased class/interface/string reference arguments and results are
  validated before the body and after return, including an ignored
  argument. Class handles must match exactly; interface values must
  carry an actual class with the exact declared interface edge. String
  must be the real string carrier.
- Existing intentionally erased Ref(0) descriptors, generic containers,
  arbitrary value-record ABI and scalar register canonicalization are
  not new runtime guarantees in this stage. Exact encoded reference
  signature equality is not a substitute for a general typed container
  representation.
- Explicitly old, unmarked metadata retains the documented legacy
  embedding path for a real untagged host ObjectCell where its class
  can be determined; represented edges and signatures are still checked
  and nonobjects are always refused. The new verified path never grants
  authority from a legacy display-name guess. Dynamic reflected
  construction without an exact pinned tag cannot enter a verified
  virtual call; use typed construction. This is not authentication of
  a completely rewritten unsigned archive.

For ordinary archives with no virtual metadata, the validation avoids
building virtual maps and rejects a forged CallVirtual opcode. This is a
bounded fast-path design, not a measured overall compiler speed gain.

## 中文

现有 class/interface 支持按精确名义身份而不是类型显示名绑定分发。
新 WBC 的第 24 段为必需特性，加载时检查接口边、方法归属、独立
签名与字节码寄存器签名，并预计算具体分发目标。真正执行虚调用时，
接收者必须来自当前固定镜像的对象身份；可识别的 class/interface/string
引用实参和返回值也必须核对，未使用的实参同样检查。保留既有擦除
Ref(0)、通用容器和值结构的单独限制，不把这项契约外推为继承、
完整泛型、跨平台或整个语言验收。

## Scoped verification

`tests/fixtures/VerifiedVirtualDispatch` has same-named classes and
interfaces from two modules, a class implementing both, scalar and
nominal reference method arguments/results and explicit string dispatch.
The `verified_virtual_dispatch` core suite exercises real source and WBC
calls, rehashed raw malformed metadata (including equal-register
signedness and wrong nominal reference signature, duplicate method,
synthetic module edge and wrong code signature), partial/missing/rehashed
marker, forged nonobject/untagged/foreign/wrong-interface receiver, and
actual same-layout wrong nominal ignored argument/returned reference in
otherwise loadable WBC. Legacy unmarked compatibility is explicitly
tested using the same generated fixture with the flags removed, not
claimed to verify every historical archive.

Exact Mac Wang 1.0.10 CLI SHA-256
`fa4ad0eb8b79f538e8a2b9284b0996d23726175225447dc825b601b45eec1efd`:
final core verified virtual 7/7; strict ownership 0 diagnostics, actual
source VM/WBC/native 1/1 each (unsupported 0), registered
`wang explain E_VIRTUAL_SIGNATURE`. The portable test-entry harness copies
the four fixture modules and replaces only the `fn main()` entry alias
with `@Test fn VerifiedVirtualDispatch()`. The strict fixture selects
each interface on a separate owned instance of the same concrete class,
not prohibited simultaneous owning aliases. Earlier in the same feature
wave adjacent private-field 8/8, dual-bound 5/5 and hot-interface 3/3
passed before the final narrow nonreceiver reference guard. No Linux,
Windows or mobile native execution is inferred.
