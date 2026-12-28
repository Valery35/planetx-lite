# PlanetX Lite

[![Support development](https://img.shields.io/badge/Support-development-2ea44f)](https://github.com/Valery35/Valery35/blob/main/README.ru.md#%D0%BF%D0%BE%D0%B4%D0%B4%D0%B5%D1%80%D0%B6%D0%B0%D1%82%D1%8C-%D1%80%D0%B0%D0%B7%D1%80%D0%B0%D0%B1%D0%BE%D1%82%D0%BA%D1%83)

The [PlanetX](https://github.com/Valery35/planetx) globe without QGIS.
One Rust program for Windows, Linux and macOS, and the same program as
a web page, on phones too.

[Русский](#planetx-lite-по-русски) below.

**Web page:** https://valery35.github.io/planetx-lite/

[Engineering editor · examples and calculators (Russian)](https://valery35.github.io/planetx-lite/editor.html)

**Downloads:** [releases](https://github.com/Valery35/planetx-lite/releases)

**User guide:** [doc/manual/MANUAL.en.md](doc/manual/MANUAL.en.md)

| System | File |
|---|---|
| Windows x86_64 | `PlanetX-Lite-<version>-windows-x86_64-setup.exe` - installer, `...-portable.zip` - no installation |
| Linux x86_64 | `PlanetX-Lite-<version>-linux-x86_64.AppImage`, `...tar.gz` |
| macOS, Apple Silicon | `PlanetX-Lite-<version>-macos-aarch64.dmg` |
| macOS, Intel | `PlanetX-Lite-<version>-macos-x86_64.dmg` |
| Web page for your own server | `PlanetX-Lite-<version>-web.zip` |

File checksums are in `SHA256SUMS` in the same release.

The program is free and open source. [Support development](https://github.com/Valery35/Valery35/blob/main/README.ru.md#%D0%BF%D0%BE%D0%B4%D0%B4%D0%B5%D1%80%D0%B6%D0%B0%D1%82%D1%8C-%D1%80%D0%B0%D0%B7%D1%80%D0%B0%D0%B1%D0%BE%D1%82%D0%BA%D1%83) (Russian bank cards via SBP)

## Features

- The Earth with terrain, Esri imagery, the OpenStreetMap map,
  OpenFreeMap labels and place search.
- PlanetX `.planetx` scenes, KML and KMZ: placemarks, paths, polygons,
  overlays, tours, time slider.
- Own data: GeoTIFF and COG elevation, GeoPackage layers, LAS, LAZ and
  COPC point clouds, glTF and Collada 3D models, CSV points.
- My Places, as in PlanetX: opened scenes and files as folders, a context
  menu, rename, drag and drop. Places are kept between runs. A row, a
  folder or the whole tree saves as KML, KMZ or a `.planetx` scene.
- The Demo menu opens PlanetX demo scenes from the `demo` folder of
  [planetx-terrain](https://github.com/Valery35/planetx-terrain).
- Add-ins: WebAssembly modules in a sandbox add commands to the menu of
  a layer of My layers. The catalogue is
  [planetx-lite-addins](https://github.com/Valery35/planetx-lite-addins),
  the guide to writing them is [`addins/README.md`](addins/README.md).
- Settings: interface language, globe label language, dark or light
  appearance, vertical exaggeration.
- 16 interface languages: English, Russian, German, Spanish, French,
  Italian, Dutch, Portuguese, Turkish, Azerbaijani, Indonesian,
  Vietnamese, Chinese, Japanese, Korean, Georgian. The catalogs are
  `crates/ui/i18n/<code>.tsv`, corrections from native speakers are
  welcome.

## First start without a signature

The release files are not signed. The system warns about every program
from an unknown publisher, this is not a sign of a virus. Microsoft
checked the 0.1.0 installer and found no malware.

- **Windows:** the "Windows protected your PC" window - "More info" -
  "Run anyway".
- **macOS:** after the first attempt to open the program - System
  Settings - Privacy & Security - "Open Anyway".
- **Linux:** make the AppImage executable:
  `chmod +x PlanetX-Lite-*.AppImage`.

Every release file is built from this repository by GitHub Actions
(`.github/workflows/release.yml`). To check a downloaded file, compare
its checksum with `SHA256SUMS` of the same release. On Windows:
`Get-FileHash PlanetX-Lite-*-setup.exe` in PowerShell.

## Code signing policy

The files are not signed at the moment. If signing is added, only files
built from the source code of this repository by
`.github/workflows/release.yml` will be signed, every release approved
by hand. Project roles:

- committer - [Valery35](https://github.com/Valery35),
- reviewer - [Valery35](https://github.com/Valery35),
- approver - [Valery35](https://github.com/Valery35).

## Privacy

The program does not collect or send user information. It only contacts
the data sources it shows: Esri World Imagery, OpenStreetMap, OpenFreeMap
and Terrain Tiles on Amazon S3 tiles, Nominatim for place search, GitHub
for demos and, on the web page, for Chinese, Japanese and Korean fonts.
A scene or a file by a link loads from the address the user gave.
Requests carry the program's `User-Agent` with this repository's address.
User files stay on the user's computer.

## License

Apache 2.0, see [LICENSE](LICENSE). Copyright holder - Inform++ LLC.
Dependency licenses are in `THIRD-PARTY-LICENSES.html` in every release
package. Data sources and their terms are in the program's Data sources
window.

---

# PlanetX Lite по-русски

[![Поддержать СБП](https://img.shields.io/badge/%D0%9F%D0%BE%D0%B4%D0%B4%D0%B5%D1%80%D0%B6%D0%B0%D1%82%D1%8C-%D0%A1%D0%91%D0%9F-2ea44f)](https://github.com/Valery35/Valery35/blob/main/README.ru.md#%D0%BF%D0%BE%D0%B4%D0%B4%D0%B5%D1%80%D0%B6%D0%B0%D1%82%D1%8C-%D1%80%D0%B0%D0%B7%D1%80%D0%B0%D0%B1%D0%BE%D1%82%D0%BA%D1%83)

Глобус [PlanetX](https://github.com/Valery35/planetx) без QGIS. Одна
программа на Rust для Windows, Linux и macOS и та же программа
страницей в браузере, на телефоне тоже.

**Страница:** https://valery35.github.io/planetx-lite/

[Инженерный редактор · запуск, примеры и расчёты](https://valery35.github.io/planetx-lite/editor.html)

**Загрузки:** [выпуски](https://github.com/Valery35/planetx-lite/releases)

**Руководство:** [doc/manual/MANUAL.ru.md](doc/manual/MANUAL.ru.md)

| Система | Файл |
|---|---|
| Windows x86_64 | `PlanetX-Lite-<версия>-windows-x86_64-setup.exe` - установщик, `...-portable.zip` - без установки |
| Linux x86_64 | `PlanetX-Lite-<версия>-linux-x86_64.AppImage`, `...tar.gz` |
| macOS, Apple Silicon | `PlanetX-Lite-<версия>-macos-aarch64.dmg` |
| macOS, Intel | `PlanetX-Lite-<версия>-macos-x86_64.dmg` |
| Страница для своего сервера | `PlanetX-Lite-<версия>-web.zip` |

Контрольные суммы файлов - `SHA256SUMS` в том же выпуске.

Программа бесплатная и открытая. [Поддержать разработку](https://github.com/Valery35/Valery35/blob/main/README.ru.md#%D0%BF%D0%BE%D0%B4%D0%B4%D0%B5%D1%80%D0%B6%D0%B0%D1%82%D1%8C-%D1%80%D0%B0%D0%B7%D1%80%D0%B0%D0%B1%D0%BE%D1%82%D0%BA%D1%83)

## Что умеет

- Земля с рельефом, космоснимками Esri, картой OpenStreetMap
  и подписями OpenFreeMap, поиск места.
- Сцены `.planetx` модуля PlanetX, файлы KML и KMZ: метки, пути,
  многоугольники, наложения, туры, шкала времени.
- Свои данные: растры высот GeoTIFF и COG, слои GeoPackage, облака
  точек LAS, LAZ и COPC, 3D-модели glTF и Collada, точки CSV.
- «Мои метки», как в модуле: открытые сцены и файлы папками, меню
  правой кнопки, переименование, перетаскивание. Метки хранятся между
  запусками. Строка, папка или всё дерево сохраняется как KML, KMZ или
  сценой `.planetx`.
- Меню «Демо» - сцены модуля из папки `demo` хранилища
  [planetx-terrain](https://github.com/Valery35/planetx-terrain).
- Аддины - модули WebAssembly в песочнице добавляют команды в меню слоя
  «Моих слоёв». Каталог -
  [planetx-lite-addins](https://github.com/Valery35/planetx-lite-addins),
  руководство, как их писать, - [`addins/README.ru.md`](addins/README.ru.md).
- Настройки: язык интерфейса, язык подписей на глобусе, тёмное или
  светлое оформление, вертикальный масштаб рельефа.
- 16 языков интерфейса: английский, русский, немецкий, испанский,
  французский, итальянский, нидерландский, португальский, турецкий,
  азербайджанский, индонезийский, вьетнамский, китайский, японский,
  корейский, грузинский. Каталоги - `crates/ui/i18n/<код>.tsv`,
  поправки носителей языка приветствуются.

## Первый запуск без подписи

Файлы выпуска не подписаны. Система предупреждает о любой программе
неизвестного издателя, это не признак вируса. Microsoft проверил
установщик 0.1.0 и вредоносного кода не нашёл.

- **Windows:** окно «Система Windows защитила ваш компьютер» -
  «Подробнее» - «Выполнить в любом случае».
- **macOS:** после первой попытки открыть программу - «Системные
  настройки» - «Конфиденциальность и безопасность» - «Всё равно
  открыть».
- **Linux:** AppImage нужно сделать исполняемым:
  `chmod +x PlanetX-Lite-*.AppImage`.

Каждый файл выпуска собирается из этого хранилища в GitHub Actions
(`.github/workflows/release.yml`). Проверка скачанного файла -
сравнение его контрольной суммы с `SHA256SUMS` того же выпуска.
В Windows - `Get-FileHash PlanetX-Lite-*-setup.exe` в PowerShell.

## Подпись кода

Сейчас файлы не подписаны. Правила на случай подписи - раздел «Code
signing policy» выше.

## Приватность

Программа не собирает и не отправляет сведения о пользователе.
Она обращается только к источникам данных, которые показывает:
тайлы Esri World Imagery, OpenStreetMap, OpenFreeMap и Terrain Tiles
на Amazon S3, поиск места - Nominatim OpenStreetMap, демо и на
странице шрифты для китайского, японского и корейского - GitHub. Сцена
или файл по ссылке грузятся с адреса, который указал пользователь.
Запросы несут заголовок `User-Agent` программы с адресом этого
хранилища. Файлы пользователя остаются на его компьютере.

## Лицензия

Apache 2.0, файл [LICENSE](LICENSE). Правообладатель - ООО «Информ++».
Лицензии зависимостей - файл `THIRD-PARTY-LICENSES.html` в каждом
пакете выпуска. Источники данных и их условия - окно «Источники
данных» программы.

## Panoramas

Right-click a point on Earth and choose **Panoramas**. The Google, Yandex and
Mapillary links open in your browser without a key. On Mapillary, select a
green dot to view a street photo or panorama. For **Interactive viewer…**,
select a provider, enter your own JavaScript API key or
[Mapillary client token](https://www.mapillary.com/dashboard/developers)
and choose a search radius. Mapillary selects the closest photo returned
in the search area, which can include regular photos and 360° images. Click **Open**. Requests may incur charges. The selected provider
receives the point and its key. Use **Forget key** or close the viewer to
clear it. For local Yandex testing, add `localhost` to the JavaScript API key's
HTTP Referer list. Do not include a scheme or port. The desktop viewer
serves one page on a temporary loopback port, then closes the listener.
For web use, allow the actual website domain instead.

The desktop viewer requires WebView2 (Windows), WKWebView (macOS) or Python 3 with PyGObject, GTK 3 and WebKit2 4.1 (Linux).
