# laravel-rust-api

A small JSON API built with [Laravel for Rust](https://laravel.com/rust/docs). It's the Rust side of a benchmark
against the same API written in Laravel PHP (PHP-FPM + nginx, and Octane + FrankenPHP). The benchmark harness, the
PHP app, the deployment configs and the raw results are in the companion repository **`octane-fpm-rust-bench`**.

The code is deliberately ordinary framework code: a `#[model]`, typed `Query<T>` and `Valid<T>` input, `create!`, and
the framework's default middleware, pool sizes and runtime. There is no hand-tuning.

## Endpoints

| Endpoint | Behaviour |
|---|---|
| `GET /api/hello` | `{"message": "Hello, world!"}` |
| `GET /api/products?category=books` | The first 20 products in the category, ordered by `id`, as a bare JSON array. `422` if `category` is missing or not one of `electronics, books, clothing, home, sports, toys, food, health`. |
| `POST /api/products` | Validates `name` (required, ≤255), `sku` (required, ≤64, not unique), `price` (required, numeric, ≥0), `stock` (required, integer, ≥0), `category` (required, one of the 8) and `description` (optional, ≤2000). Returns `201` with the created product, or Laravel's standard `422` JSON. |

A product serializes with exactly `id, name, sku, price, stock, category, description, created_at, updated_at`:

```json
{"id":1,"name":"Id sed voluptatum","sku":"ELW-46414","price":"194.31","stock":525,"category":"books","description":"Et ratione libero totam nisi. ...","created_at":"2025-01-01T00:00:00.000000Z","updated_at":"2025-01-01T00:00:00.000000Z"}
```

## Where the code is

| File | What it holds |
|---|---|
| [src/models/product.rs](src/models/product.rs) | `Product` model, `Category` enum, factory |
| [src/http/handlers/products.rs](src/http/handlers/products.rs) | `index` (query filter) and `store` (validated input) |
| [src/routes/api.rs](src/routes/api.rs) | `/api/hello` and the product routes |
| [database/migrations/2026_12_02_000000_create_products_table.rs](database/migrations/2026_12_02_000000_create_products_table.rs) | The `products` table, used by the test database |
| [tests/products.rs](tests/products.rs) | Feature tests: success, validation failures and the response shape |

## Running it

```sh
cp .env.example .env         # point DATABASE_URL at a MySQL database
laravel migrate
laravel serve                # http://127.0.0.1:8000
cargo test                   # feature tests, each on an isolated copy of the database
```

In the benchmark, the app doesn't migrate or seed its own database. It reads and writes the `bench` database that
the PHP app creates and seeds (`php artisan migrate:fresh --seed`), so both apps serve byte-identical data. The
harness (`deploy/server.sh rust start` in `octane-fpm-rust-bench`) starts it with `laravel serve`, using these
settings:

- **Production environment** (`APP_ENV=production`, `APP_DEBUG=false`, `LOG_LEVEL=error`, in-memory cache and
  session, sync queue), passed as process environment variables so this repository's `.env` stays a development
  file.
- **`DATABASE_URL=mysql://root@localhost/bench?socket=/tmp/mysql.sock`:** the same database over the same Unix
  socket as the PHP app.
- **`APP_URL=http://127.0.0.1:<port>`:** in production the framework only answers requests for `APP_URL`'s host and
  returns `400` for any other.
- **A release-optimized build.** `laravel serve` builds with Cargo's dev profile, so the harness sets
  `CARGO_PROFILE_DEV_*` to Cargo's release values (opt-level 3, no debug assertions, overflow checks or debug info)
  and builds into `target/bench/`. The compile happens before the startup timer starts.

Everything else is the framework default: one Tokio worker thread per core, and a pool of 10 database connections.

## Results

Apple M5 Pro (15 cores), 48 GB RAM, macOS 27.2, MySQL 8.4. Requests per second, median of 3 × 30 s runs with
[oha](https://github.com/hatoo/oha). Every run got the expected status for 100% of requests, and all three modes
ran with the same final configuration. Expect roughly ±10–15% variation between sessions on the same machine.

| Endpoint | Concurrency | PHP-FPM + nginx | Octane + FrankenPHP | Laravel for Rust |
|---|---:|---:|---:|---:|
| `GET /api/hello` | 10 | 9,888 | 18,572 | **84,042** |
| `GET /api/hello` | 50 | 12,898 | 24,480 | **148,460** |
| `GET /api/hello` | 100 | 13,357 | 25,065 | **156,195** |
| `GET /api/products?category=books` | 10 | 3,544 | 5,104 | **37,388** |
| `GET /api/products?category=books` | 50 | 4,423 | 5,837 | **33,716** |
| `GET /api/products?category=books` | 100 | 4,389 | 5,820 | **31,932** |
| `POST /api/products` | 10 | 3,962 | 7,213 | **13,972** |
| `POST /api/products` | 50 | 5,412 | 7,918 | **13,564** |
| `POST /api/products` | 100 | 5,324 | 8,033 | **14,292** |

| | PHP-FPM + nginx | Octane + FrankenPHP | Laravel for Rust |
|---|---:|---:|---:|
| Peak memory | 640–804 MB | 185–264 MB | **33–86 MB** |
| Startup | 161 ms | 412 ms | 801 ms (includes the `laravel serve` CLI) |
| Deploy size | 268MB | 268MB | **58MB** |

Latency, memory per run and the methodology are in `octane-fpm-rust-bench`.

## Parity notes

Matching the PHP app's output exactly took a few deliberate choices:

- **Timestamps** are serialized in Laravel PHP's format (`2025-01-01T00:00:00.000000Z`) with a small
  `serialize_with` function on the model. The framework's default is RFC 3339 without fractions.
- **A missing or unknown `category`** returns `422` through `invalid!`. A required `Query<T>` field would return
  `400` instead. The one remaining difference from PHP is that a *missing* category says "The selected category is
  invalid." where PHP says "The category field is required."
- **Unsigned columns.** The PHP migration creates `id` as `BIGINT UNSIGNED` and `stock` as `INT UNSIGNED`. sqlx only
  decodes unsigned columns into unsigned Rust types, so the model uses `u64` and `u32`.
- **Time zone.** sqlx always sets the MySQL session to `+00:00`. The PHP app sets the same (`DB_TIMEZONE`), so both
  read the seeded `TIMESTAMP` values as the same instant even though the MySQL server runs in local time.

