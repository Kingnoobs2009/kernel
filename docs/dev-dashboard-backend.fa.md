# بک‌اند Dev Dashboard

این بخش یک سرویس کاربری Rust است و به کرنل، initramfs یا مسیر نصب Debian وابستگی ندارد. CLI و GUI از یک API محلی استفاده می‌کنند. کانفیگ هر پروژه در `yaiba.toml` نگهداری می‌شود؛ وضعیت انتخاب محیط و تأیید اعتماد در مسیر کاربر و بیرون از مخزن پروژه ذخیره می‌شود.

## ساخت و اجرا

در پوشهٔ `yaiba-os`:

```bash
./scripts/build-devdash-deb.sh
dpkg-deb -I dist/yaiba-devdash_0.1.0-1+yaiba1_amd64.deb
```

پس از نصب بسته، daemon را با systemd کاربر اجرا کنید:

```bash
systemctl --user daemon-reload
systemctl --user enable --now yaiba-devd.service
```

## تعریف پروژه

کپی `docs/yaiba.toml.example` در ریشهٔ یک پروژه با نام `yaiba.toml` کافی است. `flake.lock` باید همراه پروژه commit شود. profileها به outputهای `devShell` در flake اشاره می‌کنند. سرویس‌ها و taskها فقط به‌شکل آرایهٔ فرمان تعریف می‌شوند؛ daemon هیچ command stringای را با shell اجرا نمی‌کند.

```bash
yaiba-dev init
yaiba-dev status
yaiba-dev env list
yaiba-dev env check
yaiba-dev trust
yaiba-dev env use legacy-tls
yaiba-dev env shell --profile legacy-tls
yaiba-dev task run test
yaiba-dev service start api
yaiba-dev service list
yaiba-dev service logs api
yaiba-dev service stop api
```

`yaiba-dev trust` فرمان‌های ثبت‌شده در manifest را برای محتوای فعلی `yaiba.toml`، `flake.nix` و `flake.lock` تأیید می‌کند. با تغییر هر یک از این فایل‌ها تأیید دوباره لازم است. بررسی وضعیت و فهرست profileها به trust نیاز ندارد.

## API محلی

daemon روی Unix domain socket در `$XDG_RUNTIME_DIR/yaiba/devd.sock` گوش می‌دهد. دسترسی سوکت فقط برای کاربر جاری است. پروتکل یک درخواست JSON در هر اتصال و یک پاسخ JSON دارد؛ رابط نسخه‌دار از نام متدهای `v1.*` استفاده می‌کند.

درخواست:

```json
{"id":1,"method":"v1.project.describe","project":"/work/example"}
```

پاسخ موفق و خطا:

```json
{"id":1,"ok":true,"result":{"name":"example-project"}}
{"id":1,"ok":false,"error":{"code":"TRUST_REQUIRED","message":"..."}}
```

متدهای نسخهٔ اول:

| متد | ورودی اصلی | رفتار |
| --- | --- | --- |
| `v1.ping` | — | سلامت daemon |
| `v1.project.describe` | `project` | نام پروژه، اعتماد، محیط‌ها، سرویس‌ها و وضعیت پورت‌ها |
| `v1.env.list` | `project` | profileها و profile انتخاب‌شده |
| `v1.env.check` | `project` | وجود Nix، `flake.nix` و `flake.lock` |
| `v1.env.shell` | `project`, `profile?` | طرح فرمان برای بازکردن shell تعاملی تأییدشده |
| `v1.env.select` | `project`, `profile` | انتخاب محیط برای این پروژه |
| `v1.project.trust` | `project`, `confirmed: true` | تأیید اجرای فرمان‌های manifest فعلی |
| `v1.task.run` | `project`, `name` | اجرای task تأییدشده در Nix devShell |
| `v1.service.list` | `project` | وضعیت systemd کاربر و پورت‌های اعلام‌شده |
| `v1.service.start` | `project`, `name` | اجرای سرویس تأییدشده به‌شکل user service |
| `v1.service.stop` | `project`, `name` | توقف سرویس پروژه |
| `v1.service.logs` | `project`, `name`, `tail` | دریافت لاگ‌های اخیر از journal |

پاسخ `task.run` شامل exit code، زمان اجرا و حداکثر 64 KiB از هر یک از stdout و stderr است. اجرای build منتظر می‌ماند؛ سرویس‌های بلندمدت مستقل از daemon توسط systemd کاربر نگهداری می‌شوند.

## محدودهٔ این برش

این نسخه فقط provider مربوط به Nix، اجرای سرویس با systemd کاربر، اجرای task و مشاهدهٔ پورت‌های TCP را پیاده می‌کند. systemd کاربر چرخهٔ عمر و گروه فرایندها را مدیریت می‌کند؛ این برش هنوز sandbox امنیتی کامل برای کد پروژه نیست. پورت فقط «در حال listen بودن» را نشان می‌دهد و مالک فرایند را تشخیص نمی‌دهد. SSE، لاگ زنده، ادغام عملیاتی با فرمان‌های update در ALLP و نصب خودکار این binary در ایمیج Debian مرحله‌های بعدی‌اند. ALLP و ساخت ایمیج اصلی تغییر داده نمی‌شوند.
