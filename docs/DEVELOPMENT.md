# Сборка и выпуск «Ёлочки»

[Скачать готовую программу и открыть инструкцию](../README.md)

## Сборка в Windows

Нужны Windows x64, MSVC Build Tools для x64 и x86, Windows SDK и Rust с хостом `x86_64-pc-windows-msvc`. Команды PowerShell выполняются из корня репозитория. Версии инструментов и последовательность проверок взяты из [Windows release](../.github/workflows/release.yml).

### Windows x64

```powershell
rustup toolchain install 1.97.1 --profile minimal --component rustfmt --component clippy
cargo +1.97.1 fmt --check
cargo +1.97.1 clippy --locked --all-targets -- -D warnings
cargo +1.97.1 test --locked --release
cargo +1.97.1 build --locked --release --target x86_64-pc-windows-msvc
```

Результат: `target/x86_64-pc-windows-msvc/release/elochka.exe`.

### Windows x86, включая Windows 7 SP1

Для этой цели собирается стандартная библиотека из исходников.

```powershell
rustup toolchain install nightly-2026-07-14 --profile minimal --component rust-src
cargo +nightly-2026-07-14 test -Z build-std --locked --release --target i686-win7-windows-msvc
cargo +nightly-2026-07-14 build -Z build-std --locked --release --target i686-win7-windows-msvc
```

Результат: `target/i686-win7-windows-msvc/release/elochka.exe`. В выпуске этот файл называется `elochka-x86.exe`.

## Проверка с настоящим паком

Без переменной `ELOCHKA_TEST_PACK` проверки масок полного пака и кормления через окно Windows завершаются досрочно. Обычная сборка по тегу не подставляет этот файл. Для полной проверки скачайте `elochka-squirrel-v1.pack` из [выпуска](https://github.com/Smikee7/yolo4ka/releases/latest), сверьте SHA-256 и запустите тесты на Windows, указав свой путь:

```powershell
$env:ELOCHKA_TEST_PACK = 'C:\Downloads\elochka-squirrel-v1.pack'
cargo +1.97.1 test --locked --release
cargo +nightly-2026-07-14 test -Z build-std --locked --release --target i686-win7-windows-msvc
```

На чистом профиле проверьте первый запуск, смену набора, сохранение после перезапуска, работу трея и отключение автозапуска. Проверьте установку пака из файла и через сеть, появление белочки и выдачу первого подарка. Прогон на Windows Server в CI не заменяет проверку на Windows 7 SP1.

## Выпуск

1. Обновите версию в `Cargo.toml`, `Cargo.lock` и `assets/elochka.manifest`. В манифесте четвёртая часть версии равна нулю.
2. Публикация тега вида `vX.Y.Z`, совпадающего с версией пакета, запускает [сборку обеих архитектур](../.github/workflows/release.yml). После успешных проверок GitHub Actions создаёт **черновик** выпуска с `elochka.exe`, `elochka-x86.exe` и двумя файлами `.sha256`.
3. До публикации прикрепите к черновику полный `elochka-squirrel-v1.pack` и `elochka-squirrel-v1.pack.sha256`. Пак общий для обеих архитектур. Проверьте размер и SHA-256 по [src/long_visits.rs](../src/long_visits.rs). В полном паке 28 блоков. Режим `--reuse-packed-clips` в [pack_long_visits.py](../blender/pack_long_visits.py) упаковывает только три старых визита.
4. После публикации проверьте прямые ссылки в README и обновление с предыдущей версии. Если меняете графику, сравните примеры с новой сборкой.

## Ресурсы

- [Подарки под ёлкой](../assets/presents.png) созданы с OpenAI ImageGen и подготовлены как один прозрачный спрайт. Подарки ретротемы по-прежнему рисуются кодом.
- [Плетёная корзина](../assets/stand-wicker.png) и [мешковина](../assets/stand-linen.png) перерисованы с помощью OpenAI ImageGen по исходным подставкам проекта. Для «Ретро» сохранены исходные спрайты. При замене рисунков сверяйте форму переднего края с маской ствола в [stands.rs](../src/art/stands.rs).
- Пак «Лесные визиты» собран из роликов Gemini. Для белочки и передней хвои использованы отдельные маски.
- [Примеры в README](demo.webp) и [обложка для ссылки на репозиторий](social-preview.jpg) используют кадры проморолика проекта без звука. Это иллюстрации, не снимки интерфейса.
- Обложка GitHub задаётся отдельно: **Settings → Social preview → Edit → Upload an image…**. Файл в репозитории сам по себе её не меняет. [Инструкция GitHub](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/customizing-your-repositorys-social-media-preview).
