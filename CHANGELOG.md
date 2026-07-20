# Changelog

All notable changes to this project will be documented in this file. See [conventional commits](https://www.conventionalcommits.org/) for commit guidelines.

---
## [1.0.0](https://github.com/compare/v1.0.0..vv1.0.0) - 2026-07-20

### Bug Fixes

- **(admin)** validate UUID inputs and add provider/model CRUD handler tests - ([64511e1](https://github.com/commit/64511e161409ec89a26a771eebcb6aafaf96134a)) - baoyx
- **(admin)** add billing_type and quota_policy validation in create_channel - ([2f937b3](https://github.com/commit/2f937b3dda122a3d2c5c09ff0a83957992825e10)) - baoyx
- **(channel)** add default selection with localStorage persistence (#4) - ([8f3c12a](https://github.com/commit/8f3c12abc0fc729a79e19cc93e894977e5848fd6)) - baoyx
- **(channel)** fix localStorage write on toggle-off and add Chinese comments (#4) - ([0ddec0e](https://github.com/commit/0ddec0eb4b6ae62b1f9282ecf6cce523f2b91910)) - baoyx
- **(channel)** rewrite test connection handler with Toast and error handling (#4) - ([4bce490](https://github.com/commit/4bce490446489520b74e73e9af47b3e086b4afd9)) - baoyx
- **(channel)** add loading state and inline result card for test connection (#4) - ([76c40e4](https://github.com/commit/76c40e4abd46d79fd20844e7ce35926e5a3ed7a2)) - baoyx
- **(channel)** add loading state test for test connection button (#4) - ([ec44aab](https://github.com/commit/ec44aaba41b06807f54dba76f0cdab21653593b4)) - baoyx
- **(channel)** fix TypeScript type errors in test file (#4) - ([98c2e7d](https://github.com/commit/98c2e7db6ccf61e9d5e16603cc261c7ded99e55d)) - baoyx
- **(channel)** improve test connection error message with response body (#4) - ([d2e1e8c](https://github.com/commit/d2e1e8c5ce09a24035c2206f32d627c074ed9df5)) - baoyx
- **(channel)** handle 401 Unauthorized in test connection (#4) - ([06c823f](https://github.com/commit/06c823f157f7071bdaefd900a906916e030d9ff7)) - baoyx
- **(channels)** use upstream_name fallback for unresolved models in channel detail - ([5a856ad](https://github.com/commit/5a856ada7b7cdfac967331d30f8ddacb70048d87)) - baoyx
- **(channels)** upstream_name fallback in channel detail header - ([a2262c2](https://github.com/commit/a2262c27ace22a1e395c3bfbd7f2e2f5b8bd733e)) - baoyx
- **(channels)** make refresh button actually refresh channel data - ([6ff4221](https://github.com/commit/6ff422108d3a0c5d34ba6c07e31f5e96a924423c)) - baoyx
- **(channels)** force new channel health_status to Healthy and add explicit refetch - ([576ae14](https://github.com/commit/576ae14e270e9eeee2b8834c88963bde5211cf10)) - baoyx
- **(channels)** add debug logging for create_channel - ([73479dd](https://github.com/commit/73479dd0526978fab7050b11dc1dba8198e8aece)) - baoyx
- **(channels)** check HTTP status code in create_channel and add debug logging - ([f071811](https://github.com/commit/f071811fd6ec05b17ebdeae62a47c7bb925127b4)) - baoyx
- **(channels)** accept PascalCase quotaPolicy (FallbackToMetered→fallback) - ([3e714dd](https://github.com/commit/3e714dd8cf703c0ed5aa68cbc125c0c0f828ce62)) - baoyx
- **(channels)** handle undefined baseUrl in channel edit form - ([1966c59](https://github.com/commit/1966c59d2ddd20c2a5578222122c1c47c94745a8)) - baoyx
- **(channels)** use baseUrl instead of path in protocols JSON - ([4d0b76b](https://github.com/commit/4d0b76bc0a799a4ce3e6aad5bb0909c50be79890)) - baoyx
- **(channels)** validate at least one protocol selected when editing - ([8b86b46](https://github.com/commit/8b86b46f449129dda08462f040faccbb6deda563)) - baoyx
- **(channels)** i18n support for billing type and quota policy dropdowns - ([822aa4e](https://github.com/commit/822aa4e9975ad01c7d8796c7d5d0b6d9674a4c53)) - baoyx
- **(channels)** use safe map.insert for protocols to avoid serde_json panic; add monthly quota hint - ([ad0d9fb](https://github.com/commit/ad0d9fb1fd77726320e252d1931c8d5962c1ef0b)) - baoyx
- **(channels)** translate protocol/billing/quota-policy display values (support lowercase DB values) - ([53edbb8](https://github.com/commit/53edbb8f3c0afbf54eeca85bed5cb9a5e14d0c92)) - baoyx
- **(channels)** mask API key display and fix timestamp conversion (sec→ms) - ([e21e7c0](https://github.com/commit/e21e7c051b7e860a05f8025c37833290e47e97d3)) - baoyx
- **(channels)** robust timestamp formatting (auto-detect seconds vs ms) - ([c6514eb](https://github.com/commit/c6514eb231a2d150d635aba581f2a9d2247f1689)) - baoyx
- **(db)** consolidate migrations and fix legacy created_at format - ([8c1ee23](https://github.com/commit/8c1ee23cc45654a9b3335afeb32e3773fb6f10c8)) - baoyx
- **(deps)** upgrade undici to 7.28.0 and vite to 6.4.3 to clear 9 vulnerabilities - ([bd7a99b](https://github.com/commit/bd7a99bd9898780ceba0afd627d34b455790c6dc)) - baoyx
- **(desktop)** compute real total/reported/pending from SQLite buffer - ([0ad10e6](https://github.com/commit/0ad10e604d80b876a669dfffe10350f94b9810bc)) - baoyx
- **(desktop)** collapse exception collector details when disabled (#2) - ([d72241a](https://github.com/commit/d72241a99bd9ae4b41010299d4518f8c6ddd1147)) - baoyx
- **(desktop)** fix toggle switch styling — proper sizing and smooth animation (#2) - ([003aed2](https://github.com/commit/003aed26417d82794530ab38ceed8beb847269d9)) - baoyx
- **(desktop)** improve dashboard trend chart visibility - ([933f82d](https://github.com/commit/933f82db22a032f4d54d90785e0a684a93585c64)) - baoyx
- **(docs)** sync README_zh.md and remove sidecar config - ([b6b5021](https://github.com/commit/b6b5021f3add12e4b08b9b8d3f4f5e78236a137f)) - baoyx
- **(exception-collector)** add check_available() to ExceptionReporter trait (#1) - ([6a4ecbd](https://github.com/commit/6a4ecbd183d06c56f7d89a5a15966c89d4673e03)) - baoyx
- **(exception-collector)** use ~/.tokenfleet-ai/exceptions/ as default dir - ([61425ac](https://github.com/commit/61425ac74aa7bb6d830c71ea47d69a50038e9c43)) - baoyx
- **(exception-collector)** platform-aware default exceptions directory - ([4eaa310](https://github.com/commit/4eaa310f542d49fca7f36d6df09fa5b109096db5)) - baoyx
- **(frontend)** add sonner as shadcn v4 toast replacement - ([0bac099](https://github.com/commit/0bac099f91365948e0d569a11694e2f2884be365)) - baoyx
- **(frontend)** address SettingsPage review findings - ([caa0ab0](https://github.com/commit/caa0ab00cbeb7cc41322b0aaead86175ec2a7bf3)) - baoyx
- **(frontend)** add dark class to html element for shadcn dark theme - ([89e32b8](https://github.com/commit/89e32b863c99264c3f86cba8ba64ef07e5564ee8)) - baoyx
- **(frontend)** apply theme class on mount and toggle dark/light correctly - ([b0d4923](https://github.com/commit/b0d492360575545633eb23251cb9f42b6c50b489)) - baoyx
- **(frontend)** complete AgentConfigPage UI migration to shadcn semantic tokens - ([adc7e03](https://github.com/commit/adc7e03b4382150e89578aa673b5351b8826ab91)) - baoyx
- **(i18n)** fix missing translation keys in channel management - ([5a74dea](https://github.com/commit/5a74deacd3b1b644754d6ff8560a32600473794d)) - baoyx
- **(i18n)** localize delete confirmation dialog button labels - ([e83fca9](https://github.com/commit/e83fca9a46c5bbc1b0de97a69cbcce869aae4fa9)) - baoyx
- **(proxy-*)** restore crate-level attributes and remove dead code - ([711fb2d](https://github.com/commit/711fb2d3522607402c364c8c4ef74ff3bbb832e2)) - baoyx
- **(proxy-core)** correct doc comment reference to ProxyError variant - ([d34c335](https://github.com/commit/d34c335614a75cf717ca1d4842ed7a00c6cac1a5)) - baoyx
- **(proxy-storage)** improve error handling for timestamps and quota overflow - ([40cbc1a](https://github.com/commit/40cbc1a8f3cc33803b844b71cc95eff402b5e402)) - baoyx
- **(proxy-storage)** consolidate migration logic in run_migrations() - ([b883b1d](https://github.com/commit/b883b1d3a562aba29e4edb7d0e3df46b0a96f3dc)) - baoyx
- **(security)** resolve 3 high-severity dependency vulnerabilities - ([eee9b82](https://github.com/commit/eee9b82ffbd5e24c9216083e4e06f437cb9648eb)) - baoyx
- **(storage)** include currency in model update SQL; add ModelUpdate type - ([58b5334](https://github.com/commit/58b5334936343184d8d9c5bd513e6e1a7159f080)) - baoyx
- **(storage)** run proxy-storage migrations in test setups for shared tables - ([468289b](https://github.com/commit/468289b72de0cebe47ed9372e7af016ba56526b3)) - baoyx
- **(storage)** reconcile mapping billing on startup + router integration tests - ([882833f](https://github.com/commit/882833f7ae2748fc91d2c6c7daf9d88d71f06443)) - baoyx
- **(tauri)** remove dead AppConfig and unify DB path env var - ([42b6f8e](https://github.com/commit/42b6f8e45681096fc757db2a5acf2ccb212563a7)) - baoyx
- **(topology)** show error state instead of silent empty when API fails (#3) - ([69b6a8b](https://github.com/commit/69b6a8bcd15400ff0c4ae3bef6c7131175de45e6)) - baoyx
- **(topology)** show model rows even without channels; parallelize channel fetch (#3) - ([c4a7993](https://github.com/commit/c4a79931496a18ed8eeae929b6d9b867e5cd5bf1)) - baoyx
- **(topology)** fetch all channels+models in one parallel batch, group by model in frontend (#3) - ([077f783](https://github.com/commit/077f783cc7d959540d6e1b0a1da168dcd9f1dfac)) - baoyx
- **(topology)** vertical channel layout — stack channels per row instead of horizontal chain (#3) - ([c82a3b2](https://github.com/commit/c82a3b2735354f85c9aa585d2ed9254a1a85f44d)) - baoyx
- **(topology)** handle protocols as already-parsed array, not just JSON string (#3) - ([0a7a331](https://github.com/commit/0a7a331a750797615e0a7dd1978416cf283940c3)) - baoyx
- **(topology)** extract protocol field from object array in protocols (#3) - ([efff42a](https://github.com/commit/efff42af85e231716a7e053cf91ba2f50e1788a2)) - baoyx
- **(topology)** use array instead of Set for failedChannelIds state to fix reactivity (#3) - ([12f2674](https://github.com/commit/12f2674382fbe99f98d87cfaf0a89ad1d178fbb6)) - baoyx
- **(topology)** handle snake_case protocol names, improve failover when no healthy channels (#3) - ([8896012](https://github.com/commit/889601214c62255041e1cc0285848eaea90c034c)) - baoyx
- **(topology)** simulation uses priority-based primary selection, not healthStatus (#3) - ([a4729eb](https://github.com/commit/a4729ebc0fc9067f1c8df1220b557794217158d6)) - baoyx
- correct truncated release-publish command in Makefile - ([d4e5b36](https://github.com/commit/d4e5b367034bdd2ba784beb1a47bcb0ce6639308)) - baoyx
- generate random admin key instead of hardcoded default (#4) - ([c80d7f8](https://github.com/commit/c80d7f8568c156b5de6f1c40579734aa8e58745e)) - baoyx
- remove hardcoded admin key from dev-isolated.sh (#4) - ([6a565f5](https://github.com/commit/6a565f5be3ad5f13e62792b4f4a4f877698c6c12)) - baoyx
- add probe route to embedded admin router (#4) - ([a6a7ecb](https://github.com/commit/a6a7ecb789a46ee26d679fc0b1107696d3e1ee5c)) - baoyx
- replace crypto.randomUUID with useRef counter for Toast IDs (#4) - ([27585e5](https://github.com/commit/27585e587aa397d4d23a4261070a3c22a62e6448)) - baoyx
- improve Toast reliability with numeric IDs (#4) - ([3d73411](https://github.com/commit/3d73411368004072237f52f6fe744f772e210955)) - baoyx
- keep Toast simple - auto-dismiss only, no close button (#4) - ([4a98a23](https://github.com/commit/4a98a2315683317255eca3683430956fd265ae0e)) - baoyx
- resolve lint errors in SettingsPage.tsx (#4) - ([9462a1f](https://github.com/commit/9462a1fca71ad292f993a7c2bd1ad8ce2997effd)) - baoyx
- resolve all clippy pedantic lint warnings (#4) - ([0ccd26c](https://github.com/commit/0ccd26ca9de4919e94a34359c83d3be3b99232df)) - baoyx
- update MSRV to 1.96.0 to match dependency requirements - ([a9fd609](https://github.com/commit/a9fd609fda3a4db865f02bfebf52aa833d331807)) - baoyx
- replace CSS comments with JSX comments in ChannelPage - ([a70f419](https://github.com/commit/a70f419971f6a1547661df855c353be45edd9bbb)) - baoyx
- replace hardcoded chart colors with CSS custom properties in Dashboard - ([005834d](https://github.com/commit/005834de7e8e9243480ffa78c50220eaa35647c8)) - baoyx
- add missing i18n keys for channel management - ([4fc1f36](https://github.com/commit/4fc1f3660e58c11225540c8694b5b1ef524570df)) - baoyx
- resolve clippy pedantic warnings in create_channel command - ([6e9ee42](https://github.com/commit/6e9ee42a9c26d2e66804e916a89e9343ab50253d)) - baoyx
- resolve 6 code review findings — DB unification, key leakage, delete checks, cooldown, health check, billing validation - ([20d218a](https://github.com/commit/20d218a74ed49cb08cad0100b8b1a6c5de4bb35d)) - baoyx
- resolve 5 minor review findings — base_url edge case, timezone support, dedup helpers, response optimization - ([3e8fbad](https://github.com/commit/3e8fbade9bd3b48bb06f01bb742e62090e88f9a8)) - baoyx
- sync mapping billing when channel billing_type changes + fix seed data - ([b8a0777](https://github.com/commit/b8a077749fc11c73d084372fded008e36dc9a476)) - baoyx

### Documentation

- **(frontend)** document shadcn component usage (#7) - ([3853722](https://github.com/commit/385372283ee4b2d086acbc097ab5aa8b79202348)) - baoyx
- add version check & upgrade design spec for 1.1.0 - ([18be20d](https://github.com/commit/18be20d1535a4bf3b0194506bdb1ad422ee802ef)) - baoyx
- add version check & upgrade implementation plan - ([9bddff4](https://github.com/commit/9bddff4f30bbf016c5350e71ae9e03c924b111b9)) - baoyx
- add release guide with two-step workflow - ([455446d](https://github.com/commit/455446d032418eb414f550d68d9a8f51120d3322)) - baoyx
- add exception-collector design spec - ([1b2f432](https://github.com/commit/1b2f432850cfa6e4e03b1201f4850890719ede1d)) - baoyx
- add exception-collector implementation plan - ([3f872ea](https://github.com/commit/3f872ea9939917351dd5b306ef1c8831c98a792a)) - baoyx
- add exception-collector integration guides for all projects (#1) - ([7440584](https://github.com/commit/7440584a1d3142e01eca3d069213e63b24069bc2)) - baoyx
- add model flow topology UI design spec - ([4ab12e6](https://github.com/commit/4ab12e6e8e45c6f76999978f11651bade7d4daa9)) - baoyx
- add design spec for remaining shadcn/ui component migration - ([0d067f9](https://github.com/commit/0d067f934e51126418081af2cbc3b93a912c1b7a)) - baoyx
- add implementation plan for remaining shadcn migration (#7) - ([863cb4f](https://github.com/commit/863cb4f2788f3a0f46c8b154e7ff806afea94391)) - baoyx
- add implementation plan for channel detail unknown-model fallback - ([9f4f3bc](https://github.com/commit/9f4f3bced05850e4eed375d82eefa09a1daf74b3)) - baoyx
- add channel management UI design spec - ([4773b8e](https://github.com/commit/4773b8e062c87c4c8eb8c46489bb87639d9aa2e1)) - baoyx
- add channel management UI implementation plan - ([6c5cbad](https://github.com/commit/6c5cbad08ccaf7e1865a33690692068165562592)) - baoyx
- add project merge design spec - ([2be7833](https://github.com/commit/2be7833dbbd7d989a6577dc9ae8e0939745c1809)) - baoyx
- update database schema with providers table - ([2ad5a9d](https://github.com/commit/2ad5a9daccc265867629e271521567881cc2906e)) - baoyx
- rename client_name to model_id in models table - ([1439783](https://github.com/commit/143978322bb7cc4d9137a6838c694023347d7713)) - baoyx
- add field comments to database schema - ([581d114](https://github.com/commit/581d114894f5f5e45d5a4a2ebb3af0fe4d24054c)) - baoyx
- add cache tokens and detailed costs to cost_records table - ([53f7b7e](https://github.com/commit/53f7b7eb2431b0e92a317a7c9da8417ddc29112a)) - baoyx
- add channel, downstream model, protocol and duration to cost_records - ([21d1baa](https://github.com/commit/21d1baa0d8fa99d15c0696c1d7fc2c13a02ba499)) - baoyx
- add SSE events table and streaming flag to cost_records - ([7c35845](https://github.com/commit/7c358458cbaba42d3327f2311f360756d4f73488)) - baoyx
- consolidate SSE data into cost_records as summary fields - ([5f1e575](https://github.com/commit/5f1e575d7a62b1d922393a876513e3636e2b24f7)) - baoyx
- add project merge implementation plan - ([321029c](https://github.com/commit/321029c30762e36e2553b29e7dcdf85bf4d4bff6)) - baoyx
- add TTFT (Time To First Token) metric to cost_records - ([0bafe01](https://github.com/commit/0bafe0134d472e28cdc72b30c955243920a6a7c8)) - baoyx
- update plan migrations with TTFT field - ([6922801](https://github.com/commit/6922801beda7ab14747801fb3edd21f7670b27ae)) - baoyx
- update database paths for dev and prod environments - ([3635a0e](https://github.com/commit/3635a0e096963d53cbc587c97acdd433cd09e67b)) - baoyx
- use environment variable for database path configuration - ([ddff375](https://github.com/commit/ddff37578b5829932933af9af6f31335b6495564)) - baoyx
- update documentation for merged codebase - ([e0234b5](https://github.com/commit/e0234b5b89e8bfba49c7e6f7fcb5c3ecfcadcb7a)) - baoyx
- add design spec and implementation plan for protocol rewrite path editing - ([0f7909f](https://github.com/commit/0f7909f6bf830677e3b0dd3da59f241152304767)) - baoyx

### Features

- **(admin)** add POST/PUT/DELETE routes for providers and models - ([5de322e](https://github.com/commit/5de322e8538a64f39f5cf2b7203a01784ab648fb)) - baoyx
- **(admin)** support updating baseUrl and billingType in PUT /admin/channels/{id} - ([f33acc3](https://github.com/commit/f33acc3388d3253a17bea53dae4408efbafea7c2)) - baoyx
- **(admin)** add POST /admin/channels endpoint - ([f96b8d0](https://github.com/commit/f96b8d07d94a3e252a090a1ba19071aaf544ba6b)) - baoyx
- **(admin)** support updating baseUrl and billingType in PUT /admin/channels/{id} - ([d9c6928](https://github.com/commit/d9c69287bebc272c8fe0d28fd0bc232f1893511b)) - baoyx
- **(channels)** use multi-select checkboxes for protocols in create dialog - ([6d76ead](https://github.com/commit/6d76ead7cdbce4d8c65e014d543b0e82c82a5e28)) - baoyx
- **(channels)** add multi-protocol editing in channel detail - ([527bfac](https://github.com/commit/527bfac79d55b36736f64b81480f362738ec5c61)) - baoyx
- **(channels)** integrate ProtocolConfigEditor into channel edit form - ([fc3d621](https://github.com/commit/fc3d6217d88f43e41234fa8894a5eb4d03cfaaf8)) - baoyx
- **(components)** add ProtocolConfigEditor with per-protocol rewritePath - ([ff542bf](https://github.com/commit/ff542bfea53e1aedd4f00d6f91ee2837a1fbdf7c)) - baoyx
- **(desktop)** add exception collector Tauri commands (#1) - ([7827d0a](https://github.com/commit/7827d0a91fe546192454fc43af853f2868db10db)) - baoyx
- **(desktop)** auto-trigger GitHub Issue pipeline on scan (#2) - ([8aed363](https://github.com/commit/8aed363bf00bf32a42429cbfea0ff472e2704ca1)) - baoyx
- **(desktop)** dynamic scan interval with file persistence (#2) - ([1dbac19](https://github.com/commit/1dbac1953f8a81e3530b182cedf7f0674be2ece7)) - baoyx
- **(desktop)** add master toggle to enable/disable exception collector (#2) - ([ed3867f](https://github.com/commit/ed3867f4f255d544bd3f374cb30c7aff5c5f0476)) - baoyx
- **(exception-collector)** add crate skeleton and data models (#1) - ([37f4e2a](https://github.com/commit/37f4e2aeaf779f21bd6c94f57733290e5ecd5eaf)) - baoyx
- **(exception-collector)** add RetryPolicy with exponential backoff retry - ([4caf9f6](https://github.com/commit/4caf9f6502d6edf7a718826b5ef22429b398de72)) - baoyx
- **(exception-collector)** add GitHubReporter and CustomPlatformReporter (#1) - ([7510808](https://github.com/commit/75108088c3f2ec20c9ee86f3604f9a7344059838)) - baoyx
- **(exception-collector)** add LLM classifier with semantic dedup (#1) - ([aec365c](https://github.com/commit/aec365c3317bb9f0a9c7e2b5eaf47068f08bb86b)) - baoyx
- **(exception-collector)** add PipelineRunner and install() entry point (#1) - ([dfe01e2](https://github.com/commit/dfe01e2582034a77aaa558535cd471d050fbee5c)) - baoyx
- **(exception-collector)** add ExceptionBuffer::with_default_dir() convenience constructor - ([537cdcf](https://github.com/commit/537cdcf1f895c81064b91320ee7d5c52cc33df5a)) - baoyx
- **(exception-collector)** configurable exceptions dir via TOKENFLEET_EXCEPTIONS_DIR env var - ([0b107bc](https://github.com/commit/0b107bc9bf047ea2a3eada89bb90ad7fc807c9de)) - baoyx
- **(exception-collector)** auto-cleanup old reported exceptions (7 day TTL) - ([1cf109c](https://github.com/commit/1cf109cc1454ebc348073a2cc6ad2245232a2938)) - baoyx
- **(exception-collector)** add HttpLlmChannel — real HTTP-backed LLM implementation (#2) - ([0fb1858](https://github.com/commit/0fb185819cbd3ee61377701a99bac7257ba39af1)) - baoyx
- **(frontend)** add shadcn/ui and TanStack Query dependencies - ([b2036f9](https://github.com/commit/b2036f99671309656d91ae37f47511d2b6cf3c81)) - baoyx
- **(frontend)** add TanStack Query hooks for providers, models, channels - ([05ef90a](https://github.com/commit/05ef90a086486dbf347bcc424195094535be446f)) - baoyx
- **(frontend)** add shared EmptyState, Spinner, ConfirmDeleteDialog components - ([9dfd16f](https://github.com/commit/9dfd16f4ae8398032021249c9fdb53a444481059)) - baoyx
- **(frontend)** migrate ChannelPage + add provider/model CRUD UI - ([656c488](https://github.com/commit/656c48826654bf97442f043ba1617de1d1e95a13)) - baoyx
- **(frontend)** install shadcn Sheet and Checkbox components (#7) - ([7e1de68](https://github.com/commit/7e1de687001dfe93da3450a7b31c980ef62174c8)) - baoyx
- **(frontend)** update invoke.ts types and add i18n translations for channel management - ([2f972f9](https://github.com/commit/2f972f942c6d9550aa2ddf861a3c41df9701a81f)) - baoyx
- **(frontend)** add create channel dialog - ([26eec93](https://github.com/commit/26eec9334a42848521003ef198dabb67b9280a65)) - baoyx
- **(frontend)** add delete channel button with confirmation - ([a3b78c5](https://github.com/commit/a3b78c51f7e33e763a639f9cd875bee1e7c87729)) - baoyx
- **(frontend)** allow editing baseUrl and billingType in channel detail - ([840dd21](https://github.com/commit/840dd21b9d12ad356cfd53c67212330921283abc)) - baoyx
- **(frontend)** allow editing and deleting bindings in channel detail - ([d155b44](https://github.com/commit/d155b44b95b4cc46b43fd93b91f85f878b5b298a)) - baoyx
- **(i18n)** add provider, model, channel translation keys - ([832d7af](https://github.com/commit/832d7afc7876baeed594a2b10b59ef20b49a7ef4)) - baoyx
- **(i18n)** add rewritePath translation keys for channel protocols - ([1389e97](https://github.com/commit/1389e976232314de82987c368c02ca22bb216ec6)) - baoyx
- **(proxy)** embed proxy server management into Tauri application - ([14e7378](https://github.com/commit/14e7378328dfa0c65e2667b1b4c6579c43116303)) - baoyx
- **(proxy-core)** migrate proxy-core from agent-proxy-rust - ([5d47395](https://github.com/commit/5d4739502d0fd3cceb95457aa36384fcede4d62e)) - baoyx
- **(proxy-storage)** add from_pool(), TEXT row parsers, provider/model write methods - ([2ec2f79](https://github.com/commit/2ec2f79c2a9eb09ccae03a3a8355cb1a6f7896c2)) - baoyx
- **(storage)** add sync_mappings_billing trait method - ([e904228](https://github.com/commit/e90422886ef10be69581dfc8dc05ec8e1a52696e)) - baoyx
- **(storage)** implement sync_mappings_billing for SQLite - ([f2eff37](https://github.com/commit/f2eff37f361aff39aa26eba356ae013ba32912dd)) - baoyx
- **(tauri)** add update_provider and update_model commands - ([eaf2e62](https://github.com/commit/eaf2e62dd8d4d412daf5c3247981ed43986b8410)) - baoyx
- **(tauri)** update channel commands for baseUrl/billingType and optional model_id/api_key - ([ac291e8](https://github.com/commit/ac291e82d810d479bab00432738892606204da39)) - baoyx
- **(topology)** add topologyUtils with maskBaseUrl, getHealthColor, selectPrimaryChannel (#3) - ([b9912c7](https://github.com/commit/b9912c7a11f3ae4dd3ece633272629d74690fd1c)) - baoyx
- **(topology)** add FlowArrow SVG component with flow animation (#3) - ([117dc22](https://github.com/commit/117dc22da514fc7ab25607e8be8057811fdd07fd)) - baoyx
- **(topology)** add ChannelNode and ProviderNode components (#3) - ([283793d](https://github.com/commit/283793dc1d4cc8cb6999475ce7550c75ebef4cde)) - baoyx
- **(topology)** add ModelFlowRow component (#3) - ([af55a5a](https://github.com/commit/af55a5a8e8daa789eb55fdd72afecef050ec5fb5)) - baoyx
- **(topology)** add ChannelDetailDrawer component (#3) - ([2f957a5](https://github.com/commit/2f957a5d8515ccf0451623a2da963f2d5ed59c6c)) - baoyx
- **(topology)** add RouteTopologySection with data fetching and failover simulation (#3) - ([62f0b6b](https://github.com/commit/62f0b6b7c4cc505e9ec5eeea4829ed38e0b8a5c6)) - baoyx
- **(topology)** integrate RouteTopologySection into Dashboard with i18n (#3) - ([2bc1614](https://github.com/commit/2bc161476f2a5f1d1c0c41afb92c923885882bb3)) - baoyx
- **(topology)** add provider/model filter dropdowns to topology section (#3) - ([b4d9440](https://github.com/commit/b4d9440043ba74633e852da671a8f9d97b7cdff4)) - baoyx
- **(topology)** show protocol + upstream model on ChannelNode, remove redundant ProviderNode (#3) - ([ab94a5d](https://github.com/commit/ab94a5dc4ff012e79c8bfef97087d334a9646bd7)) - baoyx
- **(topology)** show all supported protocols as tags on ChannelNode (#3) - ([16cc4a0](https://github.com/commit/16cc4a0f79c4d7059af7a532baa0c1a99e95f7bc)) - baoyx
- **(topology)** cascading failover simulation — fail channels one by one, restore all (#3) - ([a1b7bec](https://github.com/commit/a1b7bec3e55bf5ce10266e02e23cee9b7d51e145)) - baoyx
- **(ui)** add two-column ModelPicker grouped by provider - ([a22eb95](https://github.com/commit/a22eb95570edb7d62d5f7efbc144f9228a00a1cd)) - baoyx
- isolated dev mode via TOKENFLEET_DATA_DIR and TOKENFLEET_PROXY_PORT - ([41dba90](https://github.com/commit/41dba90dc6340e14761b389c7a5b923ad4fa1a17)) - baoyx
- upgrade agent-proxy-rust to v1.1.1 and integrate channel probe API - ([22555b3](https://github.com/commit/22555b34133ce65b1636edda401588e45ee68b3a)) - baoyx
- add version_check module with semver comparison - ([7d2601e](https://github.com/commit/7d2601e57b53bd1cf64a98770b23e220d878aa55)) - baoyx
- add tool version status query and upgrade methods to AgentManager - ([262f0af](https://github.com/commit/262f0af249f959fab982e312967fc1581a43e1e4)) - baoyx
- add Tauri version/update commands and updater plugin - ([5a84352](https://github.com/commit/5a84352d69ece3d95a8b5fcb1d0052d6b1f09cdc)) - baoyx
- add version/update invoke wrappers and types - ([d7382a9](https://github.com/commit/d7382a9235202b98213f42b6983ff274d133bfa7)) - baoyx
- add ToolVersionCard component for dev tools - ([32b3aba](https://github.com/commit/32b3aba11b92f692e07c3f958105caff633a9ec1)) - baoyx
- integrate dev tools section into Agent Config page - ([8c8afd0](https://github.com/commit/8c8afd04c0aab72fedfb43153ddbb2c765a8f204)) - baoyx
- add i18n entries for version/update UI - ([0fda872](https://github.com/commit/0fda872f697ccfed663184862412487bed433bb7)) - baoyx
- add UpdateBanner and UpdateDialog components - ([3e731a9](https://github.com/commit/3e731a98e10ecf9c6182848d032828271f1a1294)) - baoyx
- add About section with update check to Settings page - ([cbc10bd](https://github.com/commit/cbc10bd593ee8dc724b2e5fc3ec10018b0197e16)) - baoyx
- add background update check on app startup - ([f447a49](https://github.com/commit/f447a4978429b42cc2d31a0ff03003b4f49d17a9)) - baoyx
- improve dev scripts with log cleanup, dual-repo local mode support - ([a1eb730](https://github.com/commit/a1eb73087074293129a71480b1d820a078eecd45)) - baoyx
- add tracing subscriber with file output, llm-bridge-core local patch, updater plugin - ([31ff08d](https://github.com/commit/31ff08d4dd4cf6da4f873f188c93e5e032041a5a)) - baoyx
- split release into push and publish steps for CI safety - ([d7a1a06](https://github.com/commit/d7a1a06817c60ceba70c1d25b0ac801b78c58f15)) - baoyx
- implement dedup signature computation (Task 4, #1) - ([36d6f6c](https://github.com/commit/36d6f6c2e037361667951f2c066073f73844a718)) - baoyx
- implement normalize_message with regex-based sanitization (#1) - ([bae1aa0](https://github.com/commit/bae1aa0b0cce31a984140710e7285f8f88d04d22)) - baoyx
- migrate proxy-storage from agent-proxy-rust - ([64e41ac](https://github.com/commit/64e41ac81437cea1ef732de0ae89fef2a7d89d15)) - baoyx
- migrate remaining proxy-* crates from agent-proxy-rust - ([ea17576](https://github.com/commit/ea175763e19a8d59972aa3e578ba084d5970f777)) - baoyx
- refactor desktop-core and desktop-config crates - ([69cc5e1](https://github.com/commit/69cc5e1ceed177bbe3a06ce0933924e380b96de3)) - baoyx
- implement unified database schema (V3 migration) - ([b8d7a37](https://github.com/commit/b8d7a37bc52c839131a027eb85c2efa258df5077)) - baoyx

### Miscellaneous Chores

- **(ci)** trigger CI re-run after MSRV aligned to 1.96.0 - ([3ab7a96](https://github.com/commit/3ab7a9623e3eb8968a6e67a502b72c1d14b43b44)) - baoyx
- **(exception-collector)** create repo-map.toml and fix clippy warnings (#1) - ([d1e6e70](https://github.com/commit/d1e6e705175fea3ada69f838d06d63047a1a7e6a)) - baoyx
- **(frontend)** clean up dead CSS rules after shadcn migration (#7) - ([18ab560](https://github.com/commit/18ab5603b6ddca33b36019670a93c7b53299afa9)) - baoyx
- configure updater signing public key - ([9cd4489](https://github.com/commit/9cd4489ffbc1fc35698da05df38dd2912ab45d40)) - baoyx
- add crates.io publish config for exception-collector (#2) - ([0fdc729](https://github.com/commit/0fdc729cd06fa51e6c8b8786ea69c0a7229eeef3)) - baoyx
- use exception-collector v0.1 from crates.io - ([496d5bb](https://github.com/commit/496d5bba04fc802eae5581f91c1c63910bdcc8c3)) - baoyx
- update agent-proxy-rust deps from v1.1.1 to v1.2.1 - ([03f6a2c](https://github.com/commit/03f6a2c28e301817173861b20957d8b250bb6021)) - baoyx
- remove debug logging from auth and channel modules - ([987cf6a](https://github.com/commit/987cf6a7defcc832f49b7ece5f1c5828360e0bd4)) - baoyx
- remove .cargo/config.toml local patches - ([4e1b6a9](https://github.com/commit/4e1b6a949caaee0edb8656525a8365fe9ab6a10c)) - baoyx
- restore active_admin_key to original debug-free form - ([19b6e6c](https://github.com/commit/19b6e6c39d5290bc72db3b2460678ea10664b0e6)) - baoyx
- remove editor swap file - ([42b2b22](https://github.com/commit/42b2b22b4f50706a0d802f50a5e48066f916a90b)) - baoyx
- remove debug eprintln from create_channel_handler - ([62927bf](https://github.com/commit/62927bf7531b3307b6858886928d14995dc9e866)) - baoyx
- create new crate structure skeleton - ([43b62be](https://github.com/commit/43b62beb82f45927f14e042eaca120ebf0ecfdb2)) - baoyx

### Other

- **(channel)** add debug logging to test_channel_connection (#4) - ([dbae410](https://github.com/commit/dbae41060b123101c3170584a13693a29555d4ca)) - baoyx
- **(topology)** add console.log to inspect protocols data format (#3) - ([9a12f22](https://github.com/commit/9a12f223f4989bc897ffc5eb47107d4051518aa5)) - baoyx
- **(topology)** add console.log to trace failover button click (#3) - ([0d32a6d](https://github.com/commit/0d32a6d00cbaaddb3b4b90ab5939c9f8109c5ede)) - baoyx
- generate and sign latest.json for updater - ([1eba557](https://github.com/commit/1eba55763fb477673a278ce01dbfd88d201f6e7f)) - baoyx
- #1 feat: add DedupEngine for local signature deduplication

- Create dedup.rs with DedupEngine struct wrapping Arc<ExceptionBuffer>
- Add is_duplicate(), distinct_count(), pending_batch() methods
- Add contains_signature() and unreported_samples() to ExceptionBuffer
- TDD: 8 tests covering duplicate detection, counting, pending batch
- Pass clippy pedantic - ([bfc5086](https://github.com/commit/bfc50861ff0e0a55715e2ad884872314a2cd54d8)) - baoyx
- add 0013 provider/channel/model management design; gitignore .superpowers/ - ([f7b31d9](https://github.com/commit/f7b31d98db52deccf93640e181fba8f1cbfb421a)) - baoyx
- Merge pull request #11 from TokenFleet-AI/fix/issue-9-channel-detail-unknown-model

fix(channels): resolve upstream_name model fallback in channel detail - ([9eddff6](https://github.com/commit/9eddff66cdb124ce8b4c1c8a7a8fe0c4ad8430a8)) - mc-ai
- Merge branch 'master' into worktree-channels-ui - ([7500870](https://github.com/commit/7500870ba49e31841dccbbc270fde75916c2c1bc)) - baoyx
- Merge branch 'worktree-channels-ui'

# Conflicts:
#	apps/desktop/src-tauri/src/admin.rs - ([d9a6886](https://github.com/commit/d9a6886a00fe35d34a3b4a66580df4e322cd3a9f)) - baoyx
- Merge pull request #23 from TokenFleet-AI/feat/22-protocol-rewrite-path

feat(channels): add per-protocol rewrite path editing to channel edit form - ([1bd6bdf](https://github.com/commit/1bd6bdf30b243859220dcada3f7406a03b87e855)) - mc-ai

### Refactoring

- **(commands)** rewrite channel.rs from HTTP admin API to Storage trait - ([1260c8a](https://github.com/commit/1260c8a4a3c03ef176164355b9cfedc0a563db88)) - baoyx
- **(commands)** rewrite cost/config/dashboard/system from HTTP to Storage trait - ([a9a3a43](https://github.com/commit/a9a3a43f5a21a3a88498e3ba6283fd01efe0e693)) - baoyx
- **(exception-collector)** switch to log-scanning mode with background loop (#1) - ([04c5ff3](https://github.com/commit/04c5ff3ff5fd9cf653e678660823f23ac7a3baf4)) - baoyx
- **(exception-collector)** SQLite aggregation + desktop background loop - ([e6142db](https://github.com/commit/e6142dbe16c6028af5816c5a077778904a3ec894)) - baoyx
- **(frontend)** migrate SettingsPage to shadcn/ui + TanStack Query - ([c21b376](https://github.com/commit/c21b376677d9cd3612eb0adb03b70a2549d19aac)) - baoyx
- **(frontend)** migrate AgentConfigPage to shadcn/ui + TanStack Query - ([3041bd3](https://github.com/commit/3041bd30f0a72902d4d6d77d60845f3b738d5e2b)) - baoyx
- **(frontend)** migrate SessionPage to shadcn/ui + TanStack Query - ([f227feb](https://github.com/commit/f227feb3dd154b2e42b3a26416027e43b67191d4)) - baoyx
- **(frontend)** migrate CostPage to shadcn/ui + TanStack Query - ([cc4f631](https://github.com/commit/cc4f631509c17c8520a7577b58ecf2e4dc43c048)) - baoyx
- **(frontend)** migrate Dashboard to shadcn/ui + TanStack Query - ([4c00e85](https://github.com/commit/4c00e858aa2c78e01b38a8b948a53baffb40f156)) - baoyx
- **(frontend)** migrate remaining shared components to shadcn/ui - ([38bf40c](https://github.com/commit/38bf40cac668d395062d461a9de57b3ae9d46d93)) - baoyx
- **(frontend)** migrate FlowArrow SVG to currentColor (#7) - ([c99671c](https://github.com/commit/c99671cb3ee8b3dde87f853c1ed5c722c228aa4b)) - baoyx
- **(frontend)** migrate ProviderNode to design tokens (#7) - ([e13c68d](https://github.com/commit/e13c68d4b20cc3c6354f38261267ea339984b64b)) - baoyx
- **(frontend)** migrate ChannelNode to design tokens (#7) - ([cd55c18](https://github.com/commit/cd55c1894657c91e23c0a2d37440d04d533d9557)) - baoyx
- **(frontend)** migrate ModelFlowRow to design tokens (#7) - ([7b96a0c](https://github.com/commit/7b96a0cfd51f72235ebacd7fb7ff6800b035e7f6)) - baoyx
- **(frontend)** replace ChannelDetailDrawer with shadcn Sheet (#7) - ([2821c5b](https://github.com/commit/2821c5b67b079e30387c3885efc0b314111e1399)) - baoyx
- **(frontend)** migrate RouteTopologySection to shadcn Select and Button (#7) - ([5ffe85a](https://github.com/commit/5ffe85a1d539f678bbecbe9949addcbf63e16270)) - baoyx
- **(frontend)** migrate ChannelPage tab bar to shadcn Tabs (#7) - ([ba6991c](https://github.com/commit/ba6991c525705ea9321a0580d6294186f3e9a70f)) - baoyx
- **(frontend)** migrate SettingsPage checkbox to shadcn Checkbox (#7) - ([4953539](https://github.com/commit/49535399da7be0fbb61c4dab7310afbad4242e57)) - baoyx
- **(proxy-storage)** merge V1+V2+V3 migrations into single V1 with unified schema - ([9c954ad](https://github.com/commit/9c954ad62b7c36d4be5501f981941b4d938b6d19)) - baoyx
- **(state)** replace HTTP admin fields with Storage trait and channels_swap - ([3b4abe8](https://github.com/commit/3b4abe85ba42b1d4f5a7b66fdd3101a1548594a5)) - baoyx
- **(storage)** remove duplicate table creation, proxy-storage V1 handles shared tables - ([6514954](https://github.com/commit/65149547b437287bea5caa5d0b58b979c35b94fa)) - baoyx
- move exception-collector to independent repo - ([5c25162](https://github.com/commit/5c251625faf7b33dff197e5088544dd42e3df787)) - baoyx
- remove admin HTTP layer, simplify embedded server to proxy-only - ([3f68b1f](https://github.com/commit/3f68b1fa27be45cd375a7971e5bcd44291d67534)) - baoyx

### Style

- apply rustfmt to admin_channel_ops.rs - ([fa87a3b](https://github.com/commit/fa87a3b09113370bb13e07bb925b6072efa3c94b)) - baoyx
- apply nightly rustfmt to commands/channel.rs - ([576b27a](https://github.com/commit/576b27a5c0d24d25acbcec9b294c4a172f7a5b53)) - baoyx
- rustfmt format fixes - ([ccad25b](https://github.com/commit/ccad25b531962d379298ead08bb5702272876158)) - baoyx
- rustfmt format fixes in channel.rs - ([ee577b8](https://github.com/commit/ee577b8c44898461f4d21bf1221a422c5328f8db)) - baoyx

### Tests

- **(exception-collector)** add test for check_available default (#1) - ([9fb9f7d](https://github.com/commit/9fb9f7dae0ab8938b9889d3d4607bfc898fb1aca)) - baoyx
- **(storage)** add cascade delete tests for provider->models and model->bindings - ([63ffcc2](https://github.com/commit/63ffcc2048bb247030522b9932283c6821402f86)) - baoyx
- **(storage)** add sync_mappings_billing tests - ([ea9f3c4](https://github.com/commit/ea9f3c4ec030830bd7ea3bbefcfe4db8cf8f65c0)) - baoyx
- add integration tests for version check - ([75880c7](https://github.com/commit/75880c71277925880736de3a76b97e983f329664)) - baoyx
- add QueryClientProvider to ChannelPage tests (partial fix) - ([f199995](https://github.com/commit/f199995bd3acae9ed190bfff15594e9dcbb3b0d2)) - baoyx
- add integration tests and fix pre-existing clippy violations for merged codebase - ([14f486c](https://github.com/commit/14f486ca9a44fd5bdc9b806eed40fd9bbc9fca48)) - baoyx

---
## [1.0.0] - 2026-06-15

### Bug Fixes

- **(rust)** codex direct mode appends /v1, quiet sidecar startup logs - ([a13f772](https://github.com/commit/a13f7727add561bf3999ec5989f68c739bf97ef3)) - baoyx
- CI failures — nightly rustfmt, Tauri system deps, floating promise lint - ([b666015](https://github.com/commit/b666015872427f92c2faa20dc1c483cf186d74f3)) - baoyx
- resolve all clippy errors — allow reasons, indexing_slicing, missing_errors_doc, collapsible_if - ([cee976c](https://github.com/commit/cee976cfe5da8d773127d0694abc664ccdc7987b)) - baoyx
- embedded proxy was killed after health check — keep runtime alive with pending() - ([bf1f555](https://github.com/commit/bf1f555e0439d92cb38b3104f915d50289ef1410)) - baoyx
- use active_admin_key() everywhere so random-generated key works in release builds - ([fb7592d](https://github.com/commit/fb7592dfb8aab18e143472d467d3ed04ad119dcb)) - baoyx
- remove unused async from linux/windows keychain + cfg test imports for non-macos - ([c78941e](https://github.com/commit/c78941e7650e2f2f2c7d7250fb81b20928995d19)) - baoyx
- clippy 1.96.0 lints — duration_suboptimal_units, unnecessary_sort_by, trailing_comma - ([94c8503](https://github.com/commit/94c85038a6785cda4a78b2a99a1b56a65f8adf9b)) - baoyx
- enable Tauri bundler with bundle.active = true - ([c0de8f5](https://github.com/commit/c0de8f5e323a71b8ebf15a922a48ae5cc7e5b3c0)) - baoyx

### Documentation

- update README with feature details, add Chinese README and pnpm workspace config - ([c32baa4](https://github.com/commit/c32baa49c474615fb6d41c0ff1def8fb1c440d9f)) - baoyx
- git dependency integration design document - ([5743e40](https://github.com/commit/5743e40497aa869dae35d6efa855b17d1811d32d)) - baoyx

### Features

- agent config page with Claude Code proxy/direct mode setup - ([526efbf](https://github.com/commit/526efbf95b2a2e063d78ebe4ca2cee61f44cd37c)) - baoyx
- V2 sessions + V3 AI summaries + Settings page - ([da69e40](https://github.com/commit/da69e40a4cdc581ce69e7a164dd77d56795044c0)) - baoyx
- cost analysis Admin API migration, Dashboard P0/P1, Settings overhaul, RTK auto-install - ([722231f](https://github.com/commit/722231fb91f43322bde8e0e93d5922af8b06483c)) - baoyx
- app icon, invite links, dashboard trends, deps cleanup - ([3246a1e](https://github.com/commit/3246a1ee5d0b477e70a91057256d6f64c4c66716)) - baoyx
- Codex agent config, model aliases, protocol-aware routing, cost timezone - ([8005679](https://github.com/commit/800567926b086d00af3f700311e818aac236f159)) - baoyx
- tokenless download integration + clippy pedantic fix + sidecar remote install - ([48b40b4](https://github.com/commit/48b40b45cd2d1e5796bf27136999ff2483b739fb)) - baoyx
- setup-proxy-mode.sh — toggle agent-proxy-rust between local/remote - ([e3f9e03](https://github.com/commit/e3f9e03e40bee61ceddd7b4cc0bde31aae05ce64)) - baoyx
- random admin/proxy keys at startup, x-api-key auth for /v1/* forwarding - ([f7a57e8](https://github.com/commit/f7a57e8e1e8d5c30552a619ddf74b32045561f8f)) - baoyx
- agent config auto-fills proxy x-api-key instead of generating random token - ([24a3726](https://github.com/commit/24a37263b99e685e7adf160cf0e951cccc5f88bc)) - baoyx
- persist proxy x-api-key across restarts via .proxy-key file - ([757cabc](https://github.com/commit/757cabc331eace699e3c60c294be5cb164459c7d)) - baoyx

### Miscellaneous Chores

- apply nightly rustfmt formatting - ([5db2bfb](https://github.com/commit/5db2bfb2f989692cb91a5374cc849d396f53258c)) - baoyx
- v1.0.0 release - ([14ee0eb](https://github.com/commit/14ee0eb1d68a3daa2da57867df1bec91fc71e58c)) - baoyx

### Other

- Initial commit: TokenFleet Switch

AI coding agent ops console desktop app (Tauri 2 + React + Rust).
8 crates, 222 tests — channel failover engine, cost analyzer,
agent hook installer, session scanner, SQLite storage. - ([db82427](https://github.com/commit/db8242748b319653562233419384935e7bff76e4)) - baoyx
- add multi-platform release build on tag push - ([3d71966](https://github.com/commit/3d7196653ed3fa05876aa59aa4988a5f94681551)) - baoyx
- install tauri-cli in release build job - ([4d93a7a](https://github.com/commit/4d93a7a549779db147f3d2265a3c8919a7cdc712)) - baoyx
- install frontend deps in release build job - ([786acdf](https://github.com/commit/786acdfc98606e71aaf30841ae4f31907db9ee82)) - baoyx
- comprehensive release build fixes - ([c25abb2](https://github.com/commit/c25abb28dc848145a27154fd443dc122980d5c6b)) - baoyx
- use bunx tauri build instead of cargo tauri build - ([e848fb3](https://github.com/commit/e848fb306b3b2e9270e3615c94854344a96ed70d)) - baoyx

### Refactoring

- **(desktop)** remove obsolete install_hooks command - ([e168e4e](https://github.com/commit/e168e4e6c489bcd080547b438c2d634b6a46aee4)) - baoyx
- migrate to rust-gui-template structure and consolidate crates - ([0f5ec81](https://github.com/commit/0f5ec817b74fbb0c227a67e0dd08aac00d142f09)) - baoyx
- migrate channel/model/provider CRUD to Admin API, auto-start sidecar - ([2a29532](https://github.com/commit/2a295327e7d4420f91863ca0f0a6a56f37de5ddc)) - baoyx
- embed agent-proxy-rust via git dependency, replace sidecar with in-process axum server, split lib.rs into 13 modules - ([aa62c67](https://github.com/commit/aa62c6755c32f470b74d2e4efb325c381a242d9a)) - baoyx

<!-- generated by git-cliff -->
