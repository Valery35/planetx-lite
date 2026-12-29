# Privacy Policy — PlanetX Lite

Last updated: 24 November 2026

PlanetX Lite is a 3D globe application for Windows, Linux, macOS and the web.
This policy explains what data the application handles.

## Summary

PlanetX Lite does not collect personal information, does not require an
account, and contains no analytics, telemetry or advertising. It has no
feature that sends your files, your location or your identity to the
developer.

## Data the application does not collect

- No registration and no user account.
- No analytics, crash reporting, telemetry or usage statistics.
- No advertising identifiers.
- No access to your files other than the scenes and data files you open
  yourself. These stay on your computer.

## Network requests

When enabled, observation layers query GBIF, USGS and Sensor.Community
with a rounded map area. GBIF receives any species name and year you enter.
NOAA receives a station ID for tides. NASA and GBIF receive tile coordinates.
Esri serves the active tropical cyclone forecast.

To display maps and search for places, the application requests data from
third-party services. Like any HTTP client, it sends the request itself,
your IP address (inherent to any internet connection) and a `User-Agent`
header that identifies the application:

- **Esri World Imagery** — satellite imagery tiles.
- **OpenStreetMap** — map tiles.
- **OpenFreeMap** — map labels.
- **Terrain Tiles (Amazon S3)** — elevation tiles.
- **Nominatim (OpenStreetMap)** — place search; your search text is sent to
  this service.
- **GitHub** — demo scenes, the regional catalog index and, on the web page, CJK fonts. Regional search terms and view coordinates stay on the device. Opening a result contacts the linked site.

These third parties process requests under their own privacy policies.
A scene or a file opened by a link is loaded from the address you provide.
The developer does not receive or store these requests.

## Your data

Scenes, KML/KMZ files, layers and other user data remain on your device.
The application does not upload them anywhere unless you explicitly open a
remote link.

## Children

The application is not directed to children and does not knowingly collect
information from anyone.

## Changes

If this policy changes, the updated version will be published at this page.

## Contact

Valery Hronusov — xbbster@gmail.com

---

# Политика конфиденциальности — PlanetX Lite

Обновлено: 24 ноября 2026 года

PlanetX Lite — программа трёхмерного глобуса для Windows, Linux, macOS и
браузера. Здесь описано, какие данные она обрабатывает.

## Кратко

PlanetX Lite не собирает персональные данные, не требует учётной записи и
не содержит аналитики, телеметрии или рекламы. В программе нет функции,
которая отправляет ваши файлы, местоположение или личность разработчику.

## Какие данные программа не собирает

- Нет регистрации и учётной записи.
- Нет аналитики, отчётов о сбоях, телеметрии и статистики использования.
- Нет рекламных идентификаторов.
- Нет доступа к вашим файлам, кроме сцен и данных, которые вы открываете
  сами. Они остаются на вашем компьютере.

## Сетевые запросы

Включённые слои наблюдений передают округлённые границы участка в GBIF,
USGS и Sensor.Community. GBIF также получает введённые название вида и год.
Для приливов в NOAA передаётся номер станции. NASA и GBIF получают номера
тайлов. У Esri запрашивается прогноз по действующим тропическим циклонам.

Чтобы показывать карты и искать места, программа запрашивает данные у
сторонних сервисов. Как любой HTTP-клиент, она передаёт сам запрос, ваш
IP-адрес (неотъемлемая часть любого подключения к интернету) и заголовок
`User-Agent`, по которому видно программу:

- **Esri World Imagery** — космоснимки.
- **OpenStreetMap** — карта.
- **OpenFreeMap** — подписи на карте.
- **Terrain Tiles (Amazon S3)** — тайлы рельефа.
- **Nominatim (OpenStreetMap)** — поиск места; текст запроса уходит в этот
  сервис.
- **GitHub** — демонстрационные сцены, индекс региональных каталогов и, на странице, шрифты CJK. Поиск по индексу оставляет запрос и координаты вида на устройстве. При открытии результата браузер обращается к выбранному сайту.

Эти сервисы обрабатывают запросы по своим политикам конфиденциальности.
Сцена или файл по ссылке загружаются с адреса, который вы указали.
Разработчик не получает и не хранит эти запросы.

## Ваши данные

Сцены, файлы KML/KMZ, слои и другие пользовательские данные остаются на
вашем устройстве. Программа никуда их не отправляет, если вы сами не
откроете удалённую ссылку.

## Дети

Программа не предназначена для детей и не собирает сведения о ком-либо.

## Изменения

При изменении политики новая версия будет опубликована на этой странице.

## Контакты

Валерий Хронусов — xbbster@gmail.com

## Optional panoramas

Opening a panorama link sends the selected coordinates to Google, Yandex or Mapillary. MapillaryJS is loaded from jsDelivr.
The Mapillary search sends a bounding box and the client token to Mapillary.
The interactive viewer loads the selected provider's JavaScript and sends
it your coordinates and the API key you enter for that provider. Provider
terms, fees and restrictions apply. The viewer keeps keys in memory until
you close it or forget the key. Keys are not included in exported scenes.
