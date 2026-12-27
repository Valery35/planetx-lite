# Публикация выпусков

Порядок объявления выпусков PlanetX Lite и модуля PlanetX для QGIS.
Список ведётся здесь, сессии модуля читают этот же файл. Хабр и GIS-Lab
не используются, решение автора от 28 октября 2026 года.

## Правила

- Площадки делятся на четыре группы, решение автора от 7 ноября
  2026 года (прежде - все площадки на каждый выпуск, решение
  от 4 ноября).
  - Всегда, каждый выпуск: выпуск GitHub, Dropbox, сайт informpp.ru
    («Что нового» и главная), Telegram @qgis_isolines, ВК (запись
    на стене, статья - только для крупного выпуска), X,
    LinkedIn, Facebook, каталог QGIS (только модуль). Выпуск
    RustPlanetX идёт ещё и в Telegram t.me/rustgis, решение автора
    от 12 ноября 2026 года.
  - Иногда, крупный выпуск или тема, близкая площадке: OSGeo
    Discourse (ответ в своей теме), форум OSM (пишет только автор,
    когда новое касается данных OSM, без частых постов), linux.org.ru
    (только по решению автора), Reddit r/rust, r/gis, r/QGIS (пишет
    автор, reddit.com закрыт для браузеров помощника).
  - Витрины, по состоянию заявок: AlternativeTo, winget, Flathub,
    Homebrew.
  - Никогда: Хабр, GIS-Lab, форум Rust (учётная запись заморожена),
    Show HN, awesome-списки, This Week in Rust.
- Учётные записи создаёт и подтверждает автор. Доступ OAuth выдаётся
  только по отдельному согласию автора.
- Помощник публикует через Claude in Chrome в окне с группой вкладок
  Claude. Вход в другом окне Chrome помощнику не виден.
- Каждая публикация проверяется после отправки - запись открывается
  и сверяется. Ссылка на неё заносится в журнал ниже.
- Тексты на английском - для международных площадок, на русском -
  для Telegram, ВК, Facebook и раздела «Россия» форума OSM.
- Форумы разработчиков (OSM, Rust) не принимают анонсов, тем более
  похожих на текст ИИ: ровные списки достоинств, громкие заявления,
  «feedback is welcome». Туда пишет только автор, своими словами,
  коротко, с одним живым вопросом к сообществу. Помощник даёт факты,
  но не готовый текст. Решение автора от 6 ноября 2026 года.
- Соцсетям и витринам (X, LinkedIn, Facebook, ВК, Telegram, Mastodon,
  Reddit, каталог QGIS, AlternativeTo, winget) происхождение текста
  безразлично,
  там тексты помощника публикуются как прежде.

## Площадки

| Площадка | Учётная запись | Как публиковать |
|---|---|---|
| GitHub, выпуск | Valery35 | Сборка Release по тегу, заметки из `packaging/notes` |
| Dropbox | - | `PlanetX-Lite.zip` в `Dropbox\ИИ\PlanetX Lite` |
| Сайт informpp.ru | автор | Шесть блоков из `site/pages`, публикация по слову автора |
| Каталог QGIS (модуль) | Valery35 | plugins.qgis.org |
| Telegram, @qgis_isolines | автор | Приложение Telegram, текст через буфер, пост один раз |
| Telegram, t.me/rustgis | автор | Канал с 12 ноября 2026 года - выпуски RustPlanetX и новости RustGIS (работа Qiusheng Wu). Пост выпуска RustPlanetX, как в @qgis_isolines. Новости RustGIS - из утренней задачи «Новости RustGIS для RustPlanetX», только по слову автора |
| ВК, vk.ru/qgismodules | автор | Пост или статья через Claude in Chrome |
| Форум OSM, community.openstreetmap.org | Valery35 | Пишет только автор, своими словами. С 7 ноября 2026 года учётная запись без ограничений (уровень доверия 0), темы Lite 149678 и 149680 открыты для ответов, тема 149679 удалена |
| Форум Rust, users.rust-lang.org | автор, вход через GitHub | Не публиковать: 6 ноября 2026 года учётная запись заморожена с причиной «slop», пост о 0.22.0 удалён |
| OSGeo Discourse, discourse.osgeo.org | автор, вход через GitHub | Раздел General (id 4) |
| LinkedIn | автор | Пост на английском с хештегами, без продвижения |
| Facebook | автор | Пост на русском на странице автора |
| X, @Valery35 | автор | До 280 знаков, ссылка считается за 23 |
| Mastodon, en.osm.town | Vaery35 | Пост на английском, с 1.40.0 |
| linux.org.ru | автор | Раздел «Новости», новость проходит модератора |
| Reddit r/gis, r/QGIS, r/rust | автор | Только автор, сайт закрыт для браузеров помощника |
| AlternativeTo | автор | Карточка подана 4 ноября 2026 года |
| winget | Valery35 | Пакет `InformPP.PlanetXLite`, заявка в microsoft/winget-pkgs |

Особенности площадок:

- Форум OSM. Пять тем и ответов о своих программах за сутки участники
  сочли рекламой, учётную запись заблокировали 5 ноября 2026 года.
  Mateusz Konieczny: программа мало связана с OSM, кроме того, что
  нагружает его серверы. Автор написал модераторам личным сообщением
  (группа moderators), 6 ноября блокировку сняли, темы остались
  закрытыми. Новичок (уровень доверия 0) пишет в личку только
  модераторам. Участнику можно написать через почту openstreetmap.org:
  openstreetmap.org/message/new/<имя>. Так автор ответил Zkir
  (UrbanEye3D) про 3D-здания 6 ноября 2026 года.
- Форум Rust. Пост о PlanetX Lite 0.22.0 удалён по жалобам, учётная
  запись заморожена с причиной «slop» - текст похож на сгенерированный
  ИИ, на форуме это запрещено. 6 ноября 2026 года.
- Discourse (форумы Rust и OSGeo). Ответ в своей теме - fetch POST
  /posts.json {topic_id, raw} с X-CSRF-Token из meta csrf-token.
- Mastodon на en.osm.town только для обновлений, в которых добавлено что-то новое по данным OpenStreetMap. Общие анонсы без таких изменений там воспринимаются как спам. Предел поста - 500 знаков, подсказку тегов закрывает пробел.
- OSGeo Discourse. В главный раздел QGIS темы не ставятся,
  его подразделы - языковые и региональные.
- This Week in Rust берёт проекты только из r/rust.
- Show HN закрыт для новых учётных записей Hacker News.
- awesome-списки и Homebrew принимают проекты со звёздами на GitHub.

## Журнал публикаций

### PlanetX Lite 0.35.1 и RustPlanetX 0.10.1, 28 декабря 2026 года

Обновление оформления слоёв RustGIS и сохранение высот вершин полигонов при обмене GeoJSON.

- [PlanetX Lite 0.35.1](https://github.com/Valery35/planetx-lite/releases/tag/v0.35.1) · [Веб-версия](https://valery35.github.io/planetx-lite/) · [Сборки](https://github.com/Valery35/planetx-lite/actions/runs/52170358910). Семь файлов сверены по SHA256SUMS.
- [RustPlanetX 0.10.1](https://github.com/Valery35/rustplanetx/releases/tag/v0.10.1) · [Заявка в каталог RustGIS](https://github.com/opengeos/rustgis-plugins/pull/156). Три программы совпали с общим пакетом. Проверки заявки прошли. На Windows в отдельном профиле RustGIS 0.13.0 проверены четыре команды с адаптером сессии.
- Анонсы от 28 декабря. [X](https://x.com/Valery35/status/2137304281447579724) · [ВКонтакте](https://vk.ru/wall-241229428_99) · [LinkedIn](https://www.linkedin.com/feed/update/urn:li:activity:7543071208553132032/) · [Facebook](https://www.facebook.com/valery35/posts/pfbid0i6RUp6v8fUL5eAp2fefGDs4anWU7vf5w672MmzGo6VhBCmGgjhc9hB3CGyy4rKcWl). Все четыре записи проверены по постоянным ссылкам.
- Оба уведомления автору в Telegram отправлены. Дот подтвердил сохранение восьми ссылок в «Координации рабочих чатов».

### PlanetX 1.50.0, PlanetX Lite 0.35.0 и RustPlanetX 0.10.0, 27 декабря 2026 года

Редактор объектов. Точные размеры и привязки, трёхмерные здания по команде, передача слоёв в ГИС и сравнение расчётов до и после строительства.

- [PlanetX 1.50.0](https://github.com/Valery35/planetx/releases/tag/v1.50.0) · [Каталог QGIS](https://plugins.qgis.org/plugins/planetx/version/1.50.0/). Проверены 90 шагов в QGIS 4.2.3. ZIP из каталога, GitHub и Dropbox совпал. При загрузке статус Approved был no, критических замечаний и предупреждений нет.
- [PlanetX Lite 0.35.0](https://github.com/Valery35/planetx-lite/releases/tag/v0.35.0) · [Веб-версия](https://valery35.github.io/planetx-lite/) · [Сборки](https://github.com/Valery35/planetx-lite/actions/runs/52108559024). Семь файлов проверены по SHA256SUMS.
- [RustPlanetX 0.10.0](https://github.com/Valery35/rustplanetx/releases/tag/v0.10.0) · [Заявка в каталог RustGIS](https://github.com/opengeos/rustgis-plugins/pull/156). Проверены три платформы и общий пакет. Все проверки заявки прошли.
- Анонс редактора от 27 декабря. [LinkedIn](https://www.linkedin.com/feed/update/urn:li:activity:7542941737728651264/) · [X](https://x.com/Valery35/status/2137176253811597531) · [Facebook](https://www.facebook.com/valery35/posts/pfbid02mAKow2UqYeoyR5eC6PD3AMHbVyWcvXfWEcs7xfm1rjJA4sukXuag9Z8yuiHTKjhvl) · [ВКонтакте](https://vk.ru/wall-241229428_98). Проверены все четыре публикации. Уведомления автору в Telegram доставлены по отчётам рабочих процессов GitHub.

### PlanetX 1.49.1, PlanetX Lite 0.34.1 и RustPlanetX 0.9.1, 21 декабря 2026 года

Биоразнообразие. Шесть интервалов числа записей GBIF в ячейке. В общей легенде остаются включённые группы наблюдений и линия маршрута чайки.

- [PlanetX 1.49.1](https://github.com/Valery35/planetx/releases/tag/v1.49.1) · [Каталог QGIS](https://plugins.qgis.org/plugins/planetx/version/1.49.1/). ZIP из каталога, GitHub и Dropbox совпал по SHA-256. Критических замечаний и предупреждений нет. Проверка Qt6 показывает красный значок и пустой список замечаний.
- [PlanetX Lite 0.34.1](https://github.com/Valery35/planetx-lite/releases/tag/v0.34.1) · [Веб-версия](https://valery35.github.io/planetx-lite/) · [Сборки](https://github.com/Valery35/planetx-lite/actions/runs/50676091060). Семь файлов проверены по SHA256SUMS.
- [RustPlanetX 0.9.1](https://github.com/Valery35/rustplanetx/releases/tag/v0.9.1) · [Заявка в каталог RustGIS](https://github.com/opengeos/rustgis-plugins/pull/150). Отдельные программы для трёх платформ совпали с общим пакетом.
- В Dropbox обновлены папки PlanetX, PlanetX Lite и RustPlanetX. Задания уведомления автора в Telegram успешно завершены во всех трёх репозиториях.

### PlanetX 1.49.0, PlanetX Lite 0.34.0 и RustPlanetX 0.9.0, 20 декабря 2026 года

Биоразнообразие GBIF и пример маршрута чайки, пролёты спутников над заданным местом, гидропосты и приливы, тропические циклоны, датчики воздуха и аномалии температуры поверхности океана.

- [PlanetX для QGIS](https://github.com/Valery35/planetx/releases/tag/v1.49.0) · [Архив плагина](https://github.com/Valery35/planetx/releases/download/v1.49.0/planetx-1.49.0.zip)
- [PlanetX Lite](https://github.com/Valery35/planetx-lite/releases/tag/v0.34.0) · [Веб-версия](https://valery35.github.io/planetx-lite/) · [Сборки](https://github.com/Valery35/planetx-lite/actions/runs/50648539548)
- [RustPlanetX](https://github.com/Valery35/rustplanetx/releases/tag/v0.9.0) · [Заявка в каталог RustGIS](https://github.com/opengeos/rustgis-plugins/pull/150)

- [Каталог QGIS](https://plugins.qgis.org/plugins/planetx/version/1.49.0/) · [X](https://x.com/Valery35/status/2134735651677298789) · [Facebook](https://www.facebook.com/valery35/posts/pfbid0tg3dppAVQViLAi3oMF3hXczX3vjXV3wDpcwSjtUPXvhHudcXackaHTGkCmypepYl) · [LinkedIn](https://www.linkedin.com/feed/update/urn:li:activity:7540500581816246272/) · [VK](https://vk.ru/wall-241229428_95)
- 21 декабря 2026 года. Анонс на en.osm.town удалён по просьбе автора. В выпуске нет изменений по данным OSM.

### PlanetX Lite 0.33.0, 15 декабря 2026 года

Калькулятор растров, чтение TIFF по участкам, GeoTIFF и COG с масками, просмотр локальных VPC. В анонсе на примере 0 м, −2 м и пропуска показано, как маска сохраняет обе высоты.

- [Выпуск](https://github.com/Valery35/planetx-lite/releases/tag/v0.33.0) · [Веб-версия](https://valery35.github.io/planetx-lite/) · [Сборки](https://github.com/Valery35/planetx-lite/actions/runs/49557719146)
- [Telegram](https://t.me/qgis_isolines/278) · [Facebook](https://www.facebook.com/valery35/posts/pfbid02CMstWnmDv2kFhYYsxGr1akTYwJ8wBhaMSqKBMG62xuuxFNuVrywBPTsXpwo2zS29l) · [LinkedIn](https://www.linkedin.com/feed/update/urn:li:activity:7538614915188789248/) · [VK](https://vk.ru/wall-241229428_94) · [Mastodon](https://en.osm.town/@Vaery35/117790858014082337) · [X](https://x.com/Valery35/status/2132849223510917424)

### PlanetX Lite 0.32.3 и пять модулей для RustGIS 0.11, 14 декабря 2026 года

В общем анонсе показано, как Routeliner сохраняет профиль за границей растра. Из 301 пикета высоты совпали у 240, у остальных 61 отметки остались пустыми и для GeoTIFF, и для сетки в GeoPackage.

- [Routeliner 0.2.6](https://github.com/Valery35/routeliner-rustgis/releases/tag/rustgis-v0.2.6) · [PlanetX Lite 0.32.3](https://github.com/Valery35/planetx-lite/releases/tag/v0.32.3) · [RustPlanetX 0.8.4](https://github.com/Valery35/rustplanetx/releases/tag/v0.8.4) · [Isoliner 0.1.51](https://github.com/Valery35/isoliner-rustgis/releases/tag/rustgis-v0.1.51) · [Isoliner3D 0.7.3](https://github.com/Valery35/isoliner-scene/releases/tag/rustgis-v0.7.3) · [Topoliner 0.1.5](https://github.com/Valery35/topoliner-rustgis/releases/tag/rustgis-v0.1.5)
- [Telegram](https://t.me/qgis_isolines/277) · [X](https://x.com/Valery35/status/2132357049551851912) · [LinkedIn](https://www.linkedin.com/feed/update/urn:li:activity:7538122647776198656/) · [VK](https://vk.ru/wall-241229428_93) · [Mastodon](https://en.osm.town/@Vaery35/117783166269140549) · [Facebook](https://www.facebook.com/valery35/posts/pfbid02BaE9dc1EBRMonrAsBPaFb4Vnhk5QRAN2tMWM121tqFumN9GntZrLaogtvzWFXhGEl)

### PlanetX Lite 0.32.2 и RustPlanetX 0.8.2, 13 декабря 2026 года

В [браузере](https://valery35.github.io/planetx-lite/) доступны высота растительности и кроны по CHMv2, сравнение двух лет и распознавание по образцам AlphaEarth. На участке 3 × 3 км в Екатеринбурге проверили сравнение 2017 и 2025 годов и классификацию по трём точкам на воде и трём на застройке. Исправили сдвиг карты после выбора образца.

- [PlanetX Lite 0.32.2](https://github.com/Valery35/planetx-lite/releases/tag/v0.32.2) · [RustPlanetX 0.8.2](https://github.com/Valery35/rustplanetx/releases/tag/v0.8.2) · [заявка №135 в каталог RustGIS](https://github.com/opengeos/rustgis-plugins/pull/135). Проверены семь пакетов Lite и SHA256SUMS, общий пакет RustPlanetX и файлы для трёх платформ.
- [Telegram, общий анонс Lite и RustPlanetX](https://t.me/qgis_isolines/271). В @rustgis отдельный пост не вышел. У бота нет доступа к каналу.
- Анонсы веб-версии. [X](https://x.com/Valery35/status/2131895101014376616) · [Facebook](https://www.facebook.com/valery35/posts/pfbid02bJvsqCZ5N8rtvV6usfFPjK4d9GyEHKBDdQ9UYLMuBpgdnaE8H7CySYukhFe1bWVyl) · [LinkedIn](https://www.linkedin.com/feed/update/urn:li:share:7537660416206913536/) · [ВК](https://vk.ru/wall-241229428_91) · [Mastodon](https://en.osm.town/@Vaery35/117775944092799302)

### PlanetX 1.48.1, PlanetX Lite 0.32.1 и RustPlanetX 0.8.1, 12 декабря 2026 года

В настольных версиях появились высота растительности и объёмные кроны CHMv2. В «Деревьях в 3D» можно задать радиус (по умолчанию 150 м), прямоугольник или многоугольник, настроить форму крон и просвет под ними. Кроны можно учитывать в видимости, тенях и инсоляции. Радиорежим включается в «Видимости». Добавлены панорамы Google, Яндекса и Mapillary.

- [PlanetX 1.48.1 для QGIS](https://github.com/Valery35/planetx/releases/tag/v1.48.1) и [каталог QGIS](https://plugins.qgis.org/plugins/planetx/version/1.48.1/). Каталог заблокировал 1.48.0 из-за двух публичных контрольных сумм Mapillary. В 1.48.1 их назначение указано для сканера. Критических замечаний нет. ZIP из каталога совпал с GitHub по SHA-256. На момент записи версия ожидает одобрения.
- Анонсы CHMv2 и анализа участка [X](https://x.com/Valery35/status/2131811295548915951), [Facebook](https://www.facebook.com/valery35/posts/pfbid02AZ2ziXJHAVdZ1cLzVYQHcdmFfKPAnwdJ8quc3YpDWhGQqGgYTDteAhb3wLQa1yfMl), [LinkedIn](https://www.linkedin.com/feed/update/urn:li:share:7537577497337679872/), [ВК](https://vk.ru/wall-241229428_90), [Mastodon](https://en.osm.town/@Vaery35/117774639140421188), [Reddit r/QGIS](https://www.reddit.com/r/QGIS/comments/1yj9ujf/testing_a_qgis_viewshed_with_a_gap_under_the_tree/).
- [PlanetX Lite](https://github.com/Valery35/planetx-lite/releases/tag/v0.32.1) и [веб-версия](https://valery35.github.io/planetx-lite/). В браузере CHMv2 недоступен. Семь пакетов сверены с SHA256SUMS. Замечания Clippy к тестам тега устранены в 5b57337, [полная проверка](https://github.com/Valery35/planetx-lite/actions/runs/48994221421) прошла.
- [RustPlanetX](https://github.com/Valery35/rustplanetx/releases/tag/v0.8.1) и [заявка №133 в каталог RustGIS](https://github.com/opengeos/rustgis-plugins/pull/133). Исполняемые файлы в общем пакете совпадают с тремя платформенными сборками.
- Telegram [PlanetX для QGIS](https://t.me/qgis_isolines/269) и [Lite и RustPlanetX](https://t.me/qgis_isolines/270).

### PlanetX для QGIS 1.47.1 — 12 декабря 2026 года

Исправлен экспорт метеостанций в GeoPackage для вида, пересекающего 180-й меридиан. [PR № 12](https://github.com/Valery35/planetx/pull/12) слит в main. Проверки CI прошли для PR, основной ветки и тега v1.47.1.

- [Выпуск GitHub](https://github.com/Valery35/planetx/releases/tag/v1.47.1) и [одобренная версия в каталоге QGIS](https://plugins.qgis.org/plugins/planetx/version/1.47.1/). SHA-256 обоих ZIP совпадает: `1b7aa0c0a8b8b1be1862c529c4eaaf459999f3de808f52ac1a0f517fa724987c`.
- В QGIS 4.2.3 проверена установленная версия 1.47.1. При повторном открытии GeoPackage рамка через 180° содержала только PADK и PASY (2), обычная — только EGLL и EHAM (2), пустая — 0. Коды станций, значения поля `metar` и счётчики совпали с ожидаемыми.

### 11 декабря 2026 года

- [Reddit, r/QGIS](https://www.reddit.com/r/QGIS/comments/1yig4le/airport_weather_observations_in_qgis_export_the/) — метеостанции в PlanetX для QGIS и экспорт видимых станций с атрибутами в GeoPackage.
- [Mastodon, en.osm.town](https://en.osm.town/@Vaery35/117768715270126778) — обзор PlanetX Lite: открытие своего GeoPackage на трёхмерном глобусе в браузере и настольные сборки.

### PlanetX 1.47.0, PlanetX Lite 0.31.5 и RustPlanetX 0.7.4, 10 декабря 2026 года

В стандартном каталоге появился слой «Метеостанции» со сводками METAR и SPECI. На каждой площадке опубликован общий анонс трёх выпусков.

- Выпуски на GitHub: [PlanetX для QGIS](https://github.com/Valery35/planetx/releases/tag/v1.47.0), [PlanetX Lite](https://github.com/Valery35/planetx-lite/releases/tag/v0.31.5), [RustPlanetX](https://github.com/Valery35/rustplanetx/releases/tag/v0.7.4).
- В [веб-версии Lite](https://valery35.github.io/planetx-lite/) проверена загрузка наблюдений. В Dropbox подтверждены семь пакетов Lite, файл SHA256SUMS и переносная сборка PlanetX-Lite.zip.
- [Telegram](https://t.me/qgis_isolines/268), [ВК](https://vk.ru/wall-241229428_89), [X](https://x.com/Valery35/status/2131089028288229815), [Mastodon](https://en.osm.town/@Vaery35/117763368145943777), [LinkedIn](https://www.linkedin.com/feed/update/urn:li:activity:7536855292995833856/), [Facebook](https://www.facebook.com/valery35/posts/pfbid02akvtN7VoqQfzESY3XYs8w7AvBSmYuGrWsKAPvVjiYvTP8dYXSYmMVgjjfnph56Ual).

### PlanetX 1.46.1, PlanetX Lite 0.31.1 и RustPlanetX 0.7.1, 3 декабря 2026 года

Исправление крыш без указанной формы. По одному общему анонсу на площадку.

- GitHub [QGIS](https://github.com/Valery35/planetx/releases/tag/v1.46.1), [Lite](https://github.com/Valery35/planetx-lite/releases/tag/v0.31.1), [RustPlanetX](https://github.com/Valery35/rustplanetx/releases/tag/v0.7.1).
- [Каталог QGIS](https://plugins.qgis.org/plugins/planetx/version/1.46.1/) одобрил выпуск. [Заявка в каталог RustGIS](https://github.com/opengeos/rustgis-plugins/pull/107) открыта.
- Пакеты обновлены в локальных папках Dropbox. Бот Telegram обработал выпуски, публикацию подтверждает автор.
- [ВК](https://vk.ru/wall-241229428_88), [X](https://x.com/Valery35/status/2128322931772027194), [Mastodon](https://en.osm.town/@Vaery35/117720180759265590), [LinkedIn](https://www.linkedin.com/feed/update/urn:li:activity:7534091575702802432/), [личная страница Facebook](https://www.facebook.com/valery35/posts/pfbid02q8k9j8W5YKJ8aUoatkvZdNBZizfKiXp5icJwuMR3EYD2vh2R53GdumBrG9yfJk7ql).

### PlanetX 1.45.2, 25 ноября 2026 года

Тексты - planetx/site/posts_1.45.2_social.md, статьи нет, выпуск малый. Исправление шипов на вальмовых крышах сложных контуров. По слову автора «Публикуй».

- Коммит выпуска 0412979, тексты 3bfaa16
- GitHub: https://github.com/Valery35/planetx/releases/tag/v1.45.2
- Каталог QGIS: https://plugins.qgis.org/plugins/planetx/version/1.45.2/
- Dropbox - planetx-1.45.2.zip в Dropbox\ИИ\PlanetX, 1.45.1 перенесена в arhiv
- Сайт informpp.ru - «Что нового» и главная модуля
- Telegram - пост бота в канале
- Mastodon: https://en.osm.town/@Vaery35/117673680589664014
- X: https://x.com/Valery35/status/2125346134335832158
- Facebook: https://www.facebook.com/valery35/posts/pfbid0uh91BRaWKda1zY5W4Qv6MZJbZGEkBk8rSjRuuqCBKU3kDnBmFQ162qQeXnNbnGjCl
- LinkedIn - пост в ленте автора
- ВК: https://vk.ru/wall-241229428_87
- Площадки группы «Иногда» - не публиковались, выпуск малый

### PlanetX Lite 0.22.0, 4 ноября 2026 года

- GitHub: https://github.com/Valery35/planetx-lite/releases/tag/v0.22.0
- ВК: https://vk.com/wall-241229428_44
- Форум OSM, Lite: https://community.openstreetmap.org/t/planetx-lite-free-3d-globe-for-desktop-and-the-browser-opens-kml-geopackage-shapefile-and-geojson/149678
- Форум OSM, модуль и Lite: https://community.openstreetmap.org/t/planetx-for-qgis-and-planetx-lite-free-3d-globes-with-osm-data-3d-buildings-routes-kml-and-tours/149679
- Форум OSM, модуль и Lite по-русски: https://community.openstreetmap.org/t/planetx-qgis-planetx-lite-3d-osm-3d-kml/149680
- Форум Rust: https://users.rust-lang.org/t/planetx-lite-0-22-0-a-3d-globe-in-rust-and-wgpu-for-desktop-and-webassembly-now-with-gis-file-layers/143483
- OSGeo Discourse: https://discourse.osgeo.org/t/planetx-a-free-3d-globe-plugin-for-qgis-and-planetx-lite-the-same-globe-without-qgis/155878
- winget: https://github.com/microsoft/winget-pkgs/pull/470778
- Telegram, LinkedIn, Facebook, X - посты 4 ноября 2026 года
- Сайт informpp.ru, Dropbox, AlternativeTo - обновлены

### PlanetX для QGIS 1.40.0, 4-5 ноября 2026 года

- GitHub: https://github.com/Valery35/planetx/releases/tag/v1.40.0
- Каталог QGIS: https://plugins.qgis.org/plugins/planetx/version/1.40.0/
- ВК, статья: https://vk.ru/@qgismodules-planetx-140-analiz-uchastka-v-qgis-chto-uzhe-est-i-chto
- ВК, пост с опросом: https://vk.ru/wall-241229428_45
- Форум OSM: ответы 2 в темах 149679 и 149680
- OSGeo Discourse: ответ 2 в теме 155878
- Mastodon: https://en.osm.town/@Vaery35/117559681201596064
- linux.org.ru: https://www.linux.org.ru/news/opensource/18414410 (прошла модерацию, в ленте новостей 6 ноября 2026 года)
- Telegram, LinkedIn, Facebook, X - посты 4 ноября 2026 года
- Сайт informpp.ru (главная, «Что нового»), Dropbox - обновлены
- Reddit r/QGIS, r/gis - опубликовал автор 5 ноября 2026 года, тексты в planetx/site/posts_1.40_social.md, ссылок на посты помощник не видит (reddit.com закрыт)

### PlanetX Lite 0.23.0, 5 ноября 2026 года

- GitHub: https://github.com/Valery35/planetx-lite/releases/tag/v0.23.0
- Формы ошибок и пожеланий: https://github.com/Valery35/planetx-lite/issues/new/choose
- ВК: https://vk.ru/wall-241229428_48
- Форум Rust: ответ 2 в теме 143483
- OSGeo Discourse: ответ 3 в теме 155878
- Mastodon: https://en.osm.town/@Vaery35/117560172295079513
- Telegram, LinkedIn, Facebook, X - посты 5 ноября 2026 года
- Сайт informpp.ru (шесть страниц, блок «Что нового» 9970), Dropbox - обновлены
- Форум OSM - не опубликовано, учётная запись заблокирована

### Формы ошибок и пожеланий на GitHub, 5 ноября 2026 года

Тексты - planetx/site/posts_issue_forms.md.

- Формы: https://github.com/Valery35/planetx/issues/new/choose и https://github.com/Valery35/planetx-lite/issues/new/choose
- Telegram: https://t.me/qgis_isolines/186
- ВК: https://vk.ru/wall-241229428_49
- OSGeo Discourse: ответ в теме 155878 отправлен на модерацию, к 6 ноября 2026 года в теме не появился
- Mastodon: https://en.osm.town/@Vaery35/117564382084961506
- X: https://x.com/Valery35/status/2118354934856872285
- LinkedIn: https://www.linkedin.com/feed/update/urn:li:activity:7524120941312933888/
- Facebook: пост на странице https://www.facebook.com/valery35/ 5 ноября 2026 года
- Форум OSM - не опубликовано, учётная запись Valery35 отключена (silenced), темы 149679 и 149680 скрыты
- linux.org.ru - не публикуется, объявление о формах не новость; Reddit - по желанию автора

### Просьба потестировать PlanetX 1.40.0 и Lite 0.23.0, 5 ноября 2026 года

Текст - planetx/site/posts_test_request.md. Разослал автор в Telegram, около 6 групп и личных чатов, список не записан.

### PlanetX 1.41.0, 6 ноября 2026 года

Тексты - planetx/site/posts_1.41.md и posts_1.41_social.md, кадр - planetx/site/planetx_post_1.41.jpg.

- GitHub: https://github.com/Valery35/planetx/releases/tag/v1.41.0
- Каталог QGIS: https://plugins.qgis.org/plugins/planetx/version/1.41.0/ (загружена 6 ноября 2026 года, не одобрена на 6 ноября, как и 1.40.0 от 4 ноября, итог проверок - после входа автора)
- Dropbox - архив скопирован
- Сайт informpp.ru - «Что нового» и главная, коммит fd9890b
- Telegram: https://t.me/qgis_isolines/187
- ВК: https://vk.ru/wall-241229428_50 (запись на стене, без статьи - выпуск небольшой)
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/4
- LinkedIn: https://www.linkedin.com/feed/update/urn:li:activity:7524352153843478528/
- Facebook: https://www.facebook.com/valery35/posts/pfbid02tghY2a3e1zidQ64PH5oWz8Pt6CE9ekiZN5kSS5KFSp7aaGWJ2JRsqcftNJWVu6Ggl
- X: https://x.com/Valery35/status/2118585519403659441 (вышел и повтор 2118585229577441567 - первый щелчок сработал с задержкой)
- Mastodon: https://en.osm.town/@Vaery35/117567996150145928
- linux.org.ru: https://www.linux.org.ru/news/opensource/18415249 (прошла модерацию, в ленте новостей)
- Форум OSM - не опубликовано, учётная запись отключена, тема 149679 удалена
- Reddit - публикует автор, текст в posts_1.41_social.md

### PlanetX 1.42.0, 7 ноября 2026 года

Тексты - planetx/site/posts_1.42.md и posts_1.42_social.md, кадр - planetx/site/planetx_post_1.42.jpg.

- GitHub: https://github.com/Valery35/planetx/releases/tag/v1.42.0
- Каталог QGIS: https://plugins.qgis.org/plugins/planetx/version/1.42.0/
- Dropbox - архив скопирован
- Сайт informpp.ru - «Что нового» и главная, коммит a517034
- Telegram: https://t.me/qgis_isolines/188
- ВК: статья https://vk.ru/@qgismodules-planetx-142-podpisi-na-globuse-izdaleka-i-sceny-dlya-vsei, запись https://vk.ru/wall-241229428_51
- Форум OSM: https://community.openstreetmap.org/t/149680/4 (ответ написал помощник модуля, правило «пишет только автор» он увидел после отправки, автору сказано)
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/5
- LinkedIn и Facebook - посты в лентах автора
- X: https://x.com/Valery35/status/2119003187101171984
- Mastodon: https://en.osm.town/@Vaery35/117574519168610306
- linux.org.ru: https://www.linux.org.ru/news/opensource/18415957, ждёт модератора
- Reddit - публикует автор

### PlanetX Lite 0.24.0, 7 ноября 2026 года

Тексты - site/posts_0.24.0_social.md, описание выпуска - packaging/notes/0.24.0.md.

- GitHub: https://github.com/Valery35/planetx-lite/releases/tag/v0.24.0
- Dropbox - PlanetX-Lite.zip 0.24.0
- Сайт informpp.ru - «Что нового» (блок 10699 при странице 10596) и главная, коммит 726912c
- ВК: https://vk.ru/wall-241229428_52 (запись со снимком 3D-зданий Парижа, без статьи)
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/6
- Mastodon: https://en.osm.town/@Vaery35/117574568530012193
- X: https://x.com/Valery35/status/2119006840084459540
- LinkedIn и Facebook - посты в лентах автора 7 ноября 2026 года
- linux.org.ru: https://www.linux.org.ru/news/opensource/18415962, ждёт модератора
- Telegram: https://t.me/qgis_isolines/189
- Форум OSM - пишет автор своими словами, факты переданы в чате
- Форум Rust - не публикуется, учётная запись заморожена
- Reddit r/rust - публикует автор, текст в site/posts_0.24.0_social.md

### PlanetX 1.42.1, 7 ноября 2026 года

Тексты - planetx/site/posts_1.42.1_social.md, статьи нет, выпуск малый.

- GitHub: https://github.com/Valery35/planetx/releases/tag/v1.42.1
- Каталог QGIS: https://plugins.qgis.org/plugins/planetx/version/1.42.1/
- Dropbox - архив скопирован
- Сайт - «Что нового» и главная по новым адресам /главная-страница/planetx/qgis-planetx, коммит 2452c12
- Telegram - бот выпуска отработал, пост в канале ждёт «Опубликовать» автора
- ВК: https://vk.ru/wall-241229428_53
- X: https://x.com/Valery35/status/2119088759341830218
- Mastodon: https://en.osm.town/@Vaery35/117575854269869269
- LinkedIn и Facebook - посты в лентах автора
- Площадки группы «Иногда» (OSGeo, форум OSM, linux.org.ru, Reddit) - не публиковались, выпуск малый

### PlanetX 1.44.1, 15 ноября 2026 года

Тексты - planetx/site/posts_1.44.1_social.md, статьи нет (заливка многоугольника через 180-й меридиан, находка Lite). По слову автора «Выпускай 1.44.1 всюду» в сессии модуля.

- Коммит выпуска d53d818
- GitHub: https://github.com/Valery35/planetx/releases/tag/v1.44.1
- Каталог QGIS: https://plugins.qgis.org/plugins/planetx/version/1.44.1/ (загружена после входа автора, ждёт проверки и одобрения)
- Dropbox - planetx-1.44.1.zip в Dropbox\ИИ\PlanetX, 1.44.0 перенесена в arhiv
- Сайт informpp.ru - «Что нового» и главная модуля, опубликовано вместе со страницами Lite 0.30.0 и Isoliner3D по согласию их сессий
- Telegram - пост бота в канале
- ВК: https://vk.ru/wall-241229428_76
- Mastodon: https://en.osm.town/@Vaery35/117619942544383214
- X: https://x.com/Valery35/status/2121910763279503614
- LinkedIn и Facebook - посты в лентах автора 15 ноября 2026 года
- Площадки группы «Иногда» - не публиковались

### PlanetX 1.44.0, 13 ноября 2026 года

Тексты - planetx/site/posts_1.44.0_social.md, статьи нет, выпуск внутренний (строки каталога на реестре, работа не изменилась). По слову автора «Выпускай» в сессии модуля, номер предложила сессия управления.

- Коммит выпуска d1e3022
- GitHub: https://github.com/Valery35/planetx/releases/tag/v1.44.0
- Каталог QGIS: https://plugins.qgis.org/plugins/planetx/version/1.44.0/ (загружена, ждёт проверки и одобрения, 1.43.2 на 13 ноября тоже не одобрена)
- Dropbox - planetx-1.44.0.zip в Dropbox\ИИ\PlanetX
- Сайт informpp.ru - «Что нового» и главная модуля, опубликовано
- Telegram - бот выпуска отработал, пост ждёт «Опубликовать» автора
- ВК: https://vk.ru/wall-241229428_70 (запись без снимка)
- Mastodon: https://en.osm.town/@Vaery35/117608126604677864
- X: https://x.com/Valery35/status/2121154565395349810
- LinkedIn и Facebook - посты в лентах автора 13 ноября 2026 года
- Площадки группы «Иногда» - не публиковались, выпуск внутренний

### PlanetX 1.43.2, 11 ноября 2026 года

Тексты - planetx/site/posts_1.43.2_social.md, статьи нет, выпуск малый. По слову автора «Выпускай» в сессии модуля. В выпуске - исправление шторки Esri Wayback по жалобе пользователя.

- Коммиты 2ede63d (выпуск), cc0c00c (тексты постов)
- GitHub: https://github.com/Valery35/planetx/releases/tag/v1.43.2
- Каталог QGIS: https://plugins.qgis.org/plugins/planetx/version/1.43.2/ (загружена, ждёт проверки и одобрения)
- Dropbox - planetx-1.43.2.zip в Dropbox\ИИ\PlanetX
- Сайт informpp.ru - «Что нового» и главная модуля, опубликовано, страница отдаёт 1.43.2
- Telegram: https://t.me/qgis_isolines/204 (бот выпуска)
- ВК: https://vk.ru/wall-241229428_65 (запись без снимка)
- Mastodon: https://en.osm.town/@Vaery35/117599402119130278
- X: https://x.com/Valery35/status/2120596198188859473
- LinkedIn и Facebook - посты в лентах автора 12 ноября 2026 года
- Площадки группы «Иногда» - не публиковались, выпуск малый
- Повтор 1.43.1 в Telegram - удалён пост 200, остался 201

### PlanetX 1.43.1, 11 ноября 2026 года

Тексты - planetx/site/posts_1.43.1_social.md, статьи нет, выпуск малый. По слову автора «Публикуй». В выпуске - высоты Terrarium без выбросов по правилу PlanetX Lite 771afc5 (коммит модуля 38c2ce7).

- Коммит выпуска 451456f
- GitHub: https://github.com/Valery35/planetx/releases/tag/v1.43.1
- Каталог QGIS: https://plugins.qgis.org/plugins/planetx/version/1.43.1/ (загружена, ждёт проверки и одобрения)
- Dropbox - planetx-1.43.1.zip в Dropbox\ИИ\PlanetX
- Сайт informpp.ru - «Что нового» и главная модуля, опубликовано, страница отдаёт 1.43.1
- Telegram: https://t.me/qgis_isolines/200 и повтор https://t.me/qgis_isolines/201 (бот выпуска отработал один раз, пост ушёл в канал дважды по кнопке «Опубликовать», повтор удаляет автор)
- ВК: https://vk.ru/wall-241229428_62 (запись без снимка)
- Mastodon: https://en.osm.town/@Vaery35/117594050211334557
- X: https://x.com/Valery35/status/2120253655827775979
- LinkedIn и Facebook - посты в лентах автора 11 ноября 2026 года
- Площадки группы «Иногда» - не публиковались, выпуск малый

### PlanetX 1.43.0, 9 ноября 2026 года

Тексты - planetx/site/posts_1.43_social.md, статьи нет. По слову автора «доделывай и публикуй».

- Коммиты a73faa4 (окно «Данные JAXA»), 954bcce (выпуск), 6919532 (страница «Что нового»)
- GitHub: https://github.com/Valery35/planetx/releases/tag/v1.43.0
- Каталог QGIS: https://plugins.qgis.org/plugins/planetx/version/1.43.0/ (загружена, ждёт проверки и одобрения)
- Dropbox - planetx-1.43.0.zip в Dropbox\ИИ\PlanetX
- Сайт informpp.ru - «Что нового» и главная модуля, коммит 6919532, опубликовано. Блок «Что нового» 1154 × 7320 короче страницы (20706), прокрутка внутри блока была и до выпуска
- Telegram: https://t.me/qgis_isolines/195 (бот выпуска)
- ВК: https://vk.ru/wall-241229428_57 (запись без снимка)
- Mastodon: https://en.osm.town/@Vaery35/117587763411210814
- X: https://x.com/Valery35/status/2119851293954941257
- LinkedIn и Facebook - посты в лентах автора 9 ноября 2026 года
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/10 (по слову автора «Да, в OSGeo»)
- Форум OSM, linux.org.ru, Reddit - не публиковались, ждут слова автора
- Лента страницы линейки planetx (planetx-scene/site/feed.json) - не обновлялась

### PlanetX Lite 0.25.0, 8 ноября 2026 года

Тексты - site/posts_0.25.0_social.md, описание выпуска - packaging/notes/0.25.0.md. По слову автора «публикуй всюду».

- GitHub: https://github.com/Valery35/planetx-lite/releases/tag/v0.25.0
- Dropbox - PlanetX-Lite.zip 0.25.0
- Сайт informpp.ru - «Что нового» (блок 11308 при странице 11203) и главная, коммит bb27ca5
- ВК: https://vk.ru/wall-241229428_54 (запись со снимком Швейцарии в карте swisstopo, без статьи)
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/7
- Mastodon: https://en.osm.town/@Vaery35/117581306652913116
- X: https://x.com/Valery35/status/2119438056155447707
- LinkedIn и Facebook - посты в лентах автора 8 ноября 2026 года
- Telegram: https://t.me/qgis_isolines/191
- linux.org.ru - не отправлялось, только по решению автора, новость о 0.24.0 ещё у модератора
- Форум OSM и Reddit r/rust - пишет автор, текст для Reddit в файле постов

### PlanetX Lite 0.26.0, 9 ноября 2026 года

Тексты - site/posts_0.26.0_social.md, описание выпуска - packaging/notes/0.26.0.md. По слову автора «публикуй всюду», пока он спал.

- Коммит выпуска 2913ee6, страница в браузере обновлена (Pages)
- GitHub: https://github.com/Valery35/planetx-lite/releases/tag/v0.26.0 (метка отправлена утром 9 ноября по слову автора «да, выпускай»)
- Dropbox - PlanetX-Lite.zip 0.26.0, собран из файлов выпуска для Windows и страницы
- Сайт informpp.ru - «Что нового» (блок 11824 при странице 11716) и главная, коммит 2913ee6, опубликовано
- Сайт informpp.ru - страница линейки `главная-страница/planetx`, в ленте Lite 0.26.0 (planetx-scene 1959981), опубликовано
- Telegram: https://t.me/qgis_isolines/193
- ВК: https://vk.ru/wall-241229428_56 (запись без снимка)
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/9
- Mastodon: https://en.osm.town/@Vaery35/117583787610816530
- X: https://x.com/Valery35/status/2119596824768004597
- LinkedIn и Facebook - посты в лентах автора 9 ноября 2026 года
- Reddit - пишет автор, тексты в файле постов. Пост RustPlanetX 0.5.2 в r/rust снят автомодератором по правилу 7, повторить с флером Project

### PlanetX Lite 0.27.0, 10 ноября 2026 года

Тексты - site/posts_0.27.0_social.md, описание выпуска - packaging/notes/0.27.0.md. По слову автора «потом всюду публикуй».

- Коммит выпуска abee928, страница в браузере обновлена (Pages)
- GitHub: https://github.com/Valery35/planetx-lite/releases/tag/v0.27.0
- Dropbox - PlanetX-Lite.zip 0.27.0, собран из файлов выпуска для Windows и страницы
- Сайт informpp.ru - «Что нового» (блок 12486 при странице 12381) и главная, коммит abee928, опубликовано
- Telegram: https://t.me/qgis_isolines/197
- ВК: https://vk.ru/wall-241229428_59 (запись с карточкой выпуска GitHub)
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/12
- Mastodon: https://en.osm.town/@Vaery35/117589159888527448
- X: https://x.com/Valery35/status/2119940763559850225
- LinkedIn и Facebook - посты в лентах автора 10 ноября 2026 года
- Reddit r/rust и r/gis - пишет автор, тексты в файле постов
- Форум OSM, linux.org.ru - не публиковались, ждут слова автора
- Лента страницы линейки planetx (planetx-scene/site/feed.json) - не обновлялась

### Лента линейки Информ++, 16 ноября 2026 года

- planetx-scene 39e7e25 - у каждого продукта свой файл
  `site/feed/<хранилище>.json`, порядок подачи - `site/FEED.md`
- 12 продуктов, 50 записей, на странице 15 свежих (число назвал автор)
- Сайт informpp.ru, страница `главная-страница/planetx` - опубликована,
  блок 1154 × 5174 при странице 5075
- С 16.11.2026 сборка ленты, отправка planetx-scene и публикация
  страницы линейки - без вопроса автору

### RustPlanetX 0.6.2, 16 ноября 2026 года

Тексты - rustplanetx/site/posts_0.6.2_social.md. Сведения от сессии RustPlanetX.

- GitHub: https://github.com/Valery35/rustplanetx/releases/tag/v0.6.2
- ВК: https://vk.ru/wall-241229428_86
- Mastodon: https://en.osm.town/@Vaery35/117627568617392241
- X: https://x.com/Valery35/status/2122398872970596827
- LinkedIn: https://www.linkedin.com/feed/update/urn:li:activity:7528164920845099008/
- Facebook: https://www.facebook.com/valery35/posts/pfbid024zQwgHZkAt3XdAx89KEY8SfgPAzycfhFH1z9EfaFo8K7zZZ9LtGrfm7JeKrhv9Myl
- Лента страницы линейки - planetx-scene 5e39505, страница опубликована 16 ноября 2026 года

### RustPlanetX 0.6.1, 15 ноября 2026 года

Тексты - site/posts_rustplanetx_0.6.1_social.md. Внутри Lite 0.30.0 (коммит c2a507d), пакет на размер (профиль size). Сведения от сессии RustPlanetX через управление.

- GitHub: https://github.com/Valery35/rustplanetx/releases/tag/v0.6.1
- Dropbox - пакет обновлён в Dropbox\ИИ\RustPlanetX
- ВК: https://vk.ru/wall-241229428_77
- Telegram: https://t.me/qgis_isolines/219 и https://t.me/rustgis/9
- Mastodon: https://en.osm.town/@Vaery35/117619993385027892
- X: https://x.com/Valery35/status/2121914013336375594
- LinkedIn и Facebook - посты в лентах автора 15 ноября 2026 года
- OSGeo Discourse - не опубликован, в Chrome нет входа

### PlanetX Lite 0.30.0, 15 ноября 2026 года

Тексты - site/posts_0.30.0_social.md, описание выпуска - packaging/notes/0.30.0.md. Главное - многоугольники и линии через меридиан 180 без хорды через Берингов пролив, дыры и щелчок у шва, слой «Муниципальные образования России» (СберИндекс), высоты I3S с геоидом. По слову автора «Выпускай» в чате Lite.

- Коммит выпуска c2a507d, метка v0.30.0, CI на 16a46d2 и сборка выпуска зелёные
- GitHub: https://github.com/Valery35/planetx-lite/releases/tag/v0.30.0
- Dropbox - PlanetX-Lite.zip 0.30.0 с ВЕРСИЯ.txt, программа собрана из c2a507d, страница - из PlanetX-Lite-0.30.0-web.zip выпуска (сборка wasm на машине автора падала на компоновке)
- Сайт informpp.ru - «Что нового» (блок 14414 при странице 14312) и главная (блок 6962 при странице 6856), коммит c2a507d, опубликовано сессией модуля вместе с её страницами и правкой Isoliner3D
- Telegram: https://t.me/qgis_isolines/219 (бот выпуска)
- ВК, запись со снимком IRYP у Берингова пролива: https://vk.ru/wall-241229428_78
- Mastodon: https://en.osm.town/@Vaery35/117620032028968441
- X: https://x.com/Valery35/status/2121916477318246460
- LinkedIn: https://www.linkedin.com/feed/update/urn:li:activity:7527682297056264192/
- Facebook - пост в ленте автора 15 ноября 2026 года
- Площадки группы «Иногда» - не публиковались
- Лента страницы линейки planetx (planetx-scene/site/feed.json) - не обновлялась

### PlanetX Lite 0.29.0, 12 ноября 2026 года

Тексты - site/posts_0.29.0_social.md, описание выпуска - packaging/notes/0.29.0.md. Архив Esri Wayback со шторкой, темы NASA GIBS по шкале времени, окно «Данные JAXA», девять подложек с предупреждением, тени 3D-зданий. По слову автора «Выпускай».

- Коммит выпуска 00cba36, метка v0.29.0, сборка выпуска и Pages зелёные
- GitHub: https://github.com/Valery35/planetx-lite/releases/tag/v0.29.0
- Dropbox - PlanetX-Lite.zip 0.29.0, собран из файлов выпуска для Windows и страницы, сверен с SHA256SUMS
- Сайт informpp.ru - «Что нового» (блок 13872 при странице 13761) и главная (блок 6961, номер версии), коммит 00cba36, опубликовано
- ВК, запись: https://vk.ru/wall-241229428_66
- Mastodon: https://en.osm.town/@Vaery35/117600807700808873
- X: https://x.com/Valery35/status/2120686186939232345
- LinkedIn: https://www.linkedin.com/feed/update/urn:li:activity:7526452191574769664/
- Facebook - пост в ленте автора 12 ноября 2026 года
- Telegram @qgis_isolines - не опубликован: доступ к приложению Telegram не дан, текст RU в файле постов
- OSGeo Discourse, Reddit, linux.org.ru - ждут слова автора. Форум OSM - учётная запись заблокирована
- Лента страницы линейки planetx (planetx-scene/site/feed.json) - не обновлялась

### PlanetX Lite 0.28.0, 10 ноября 2026 года

Тексты - site/posts_0.28.0_social.md, статья ВК - site/posts_0.28.0.md, описание выпуска - packaging/notes/0.28.0.md. Аддины и руководство по их созданию (addins/README.md и README.ru.md, раздел «Аддины» руководства пользователя, раздел на главной сайта). По слову автора «Давай публикуй. Подробно опиши как аддины создавать всюду».

- Коммит выпуска 6a2ec0c, страница в браузере обновлена (Pages)
- GitHub: https://github.com/Valery35/planetx-lite/releases/tag/v0.28.0
- Каталог аддинов: README со ссылкой на руководство, planetx-lite-addins 20a3c9f
- Dropbox - PlanetX-Lite.zip 0.28.0, собран из файлов выпуска для Windows и страницы, сверен с SHA256SUMS
- Сайт informpp.ru - «Что нового» (блок 13117 при странице 13014) и главная с разделом «Аддины» (блок 6961 при странице 6855), коммит 6a2ec0c, опубликовано
- ВК, статья: https://vk.ru/@qgismodules-addiny-planetx-lite-kak-postavit-i-kak-napisat-svoi (со снимком буфера на странице Lite)
- ВК, запись со статьёй: https://vk.ru/wall-241229428_61
- Telegram: https://t.me/qgis_isolines/199
- Mastodon: https://en.osm.town/@Vaery35/117593158777017576
- X: https://x.com/Valery35/status/2120196642854818265
- LinkedIn: https://www.linkedin.com/feed/update/urn:li:activity:7525962669288501249/
- Facebook - пост в ленте автора 10 ноября 2026 года
- OSGeo Discourse, Reddit r/rust и r/gis, форум OSM, linux.org.ru - ждут слова автора, тексты Reddit в файле постов
- Лента страницы линейки planetx (planetx-scene/site/feed.json) - не обновлялась

### RustPlanetX 0.5.9, 12 ноября 2026 года

- GitHub: https://github.com/Valery35/rustplanetx/releases/tag/v0.5.9 (внутри Lite 1728d86)
- Dropbox - опубликован
- Каталог RustGIS: заявку открывает автор, ветка rustplanetx-0.5.9
- Ответ .a1ex - в RustGIS Chat

### Канал RustPlanetX в Telegram, 12 ноября 2026 года

- Канал t.me/rustgis, пост-описание RustPlanetX: https://t.me/rustgis/3 (по слову автора)
- Закрепление поста ставит автор

### RustPlanetX 0.5.7, 11 ноября 2026 года

Тексты - site/posts_rustplanetx_0.5.7_social.md. Отмывка рельефа и затенение впадин, очистка выбросов высот Terrarium, внутри Lite 0.28.0 (коммит 771afc5). Первый выпуск скриптом rustplanetx/scripts/release.ps1. По слову автора «Публикуй всюду».

- GitHub: https://github.com/Valery35/rustplanetx/releases/tag/v0.5.7 (коммит 98e7e50, Lite 771afc5)
- Каталог расширений RustGIS - заявка opengeos/rustgis-plugins#55 переведена на 0.5.7, заголовок поправлен на 0.5.7
- Dropbox - RustPlanetX.rgplugin 0.5.7
- Mastodon: https://en.osm.town/@Vaery35/117594039832229251
- X: https://x.com/Valery35/status/2120253080893833618
- LinkedIn: https://www.linkedin.com/feed/update/urn:li:activity:7526019014167474179/
- Facebook - пост в ленте автора 11 ноября 2026 года
- ВК: https://vk.ru/wall-241229428_63
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/14
- Telegram: https://t.me/qgis_isolines/202
- Сайт informpp.ru - страница линейки `главная-страница/planetx`, в ленте RustPlanetX 0.5.7 (planetx-scene 249380a), опубликовано
- Reddit r/rust - пишет автор. Форум OSM, linux.org.ru, форум Rust - не берутся

### RustPlanetX 0.5.6, 10 ноября 2026 года

Тексты - site/posts_rustplanetx_0.5.6_social.md. Слои глобуса - в проект RustGIS, внутри Lite 0.27.0. По слову автора «Публикуй всюду».

- GitHub: https://github.com/Valery35/rustplanetx/releases/tag/v0.5.6 (коммит e65a7f6, Lite bca0458)
- Каталог расширений RustGIS - заявка opengeos/rustgis-plugins#55 переведена на 0.5.6
- Dropbox - RustPlanetX.rgplugin 0.5.6
- Mastodon: https://en.osm.town/@Vaery35/117589254775950878
- X: https://x.com/Valery35/status/2119946748894605399
- LinkedIn: https://www.linkedin.com/feed/update/urn:li:activity:7525712616003162113/
- Facebook - пост в ленте автора 10 ноября 2026 года
- ВК: https://vk.ru/wall-241229428_60
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/13
- Telegram: https://t.me/qgis_isolines/198
- Сайт informpp.ru - страница линейки `главная-страница/planetx`, в ленте RustPlanetX 0.5.6 (planetx-scene a5c74d3), опубликовано. Записей Lite 0.27.0 и модуля 1.43.0 в ленте нет - их сессии
- Reddit r/rust - пишет автор. Форум OSM, linux.org.ru, форум Rust - не берутся

### RustPlanetX 0.5.5, 10 ноября 2026 года

Тексты - site/posts_rustplanetx_0.5.5_social.md. Выпуск собирает 0.5.3-0.5.5 (Lite 0.26.0 внутри, вид в макет RustGIS, команды и навык для помощника RustGIS, оформление расчётов). 0.5.3 и 0.5.4 отдельно не анонсировались. Ночью, пока автор спал, сделаны GitHub, Dropbox и заявка в каталог. Площадки соцсетей ждут подтверждения списка автором.

- GitHub: https://github.com/Valery35/rustplanetx/releases/tag/v0.5.5 (коммит 18fb0c2, Lite baabee5)
- Каталог расширений RustGIS - 0.5.3 влит opengeos/rustgis-plugins#47 9 ноября, заявка opengeos/rustgis-plugins#55 переведена на 0.5.5 (заголовок ещё «0.5.4», меняет автор)
- Dropbox - RustPlanetX.rgplugin 0.5.5
- Список площадок автор подтвердил 10 ноября («Да, публикуй»)
- Mastodon: https://en.osm.town/@Vaery35/117588234495791999
- X: https://x.com/Valery35/status/2119881468084138163 (повторный пост 2119881653179027933 удалён по слову автора)
- LinkedIn: https://www.linkedin.com/feed/update/urn:li:activity:7525648164750651392/
- Facebook - пост в ленте автора 10 ноября 2026 года
- ВК: https://vk.ru/wall-241229428_58 (запись с карточкой выпуска GitHub)
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/11
- Сайт informpp.ru - страница линейки `главная-страница/planetx`, в ленте RustPlanetX 0.5.5 (planetx-scene 9dd2f06), опубликовано
- Telegram: https://t.me/qgis_isolines/196 (опубликован позже, не помощником этой сессии)
- Reddit r/rust - пишет автор, флер Project, текст в файле постов
- Не берутся - форум OSM, linux.org.ru, форум Rust

### RustPlanetX 0.5.2, 8 ноября 2026 года

Тексты - site/posts_rustplanetx_0.5.2_social.md. Первые публикации RustPlanetX. Сначала по слову автора вышел пост в Telegram, затем выпуск разослан по площадкам группы «всегда».

- GitHub: https://github.com/Valery35/rustplanetx/releases/tag/v0.5.2
- Каталог расширений RustGIS - заявка opengeos/rustgis-plugins#47 на 0.5.2, ждёт сопровождающих
- Dropbox - RustPlanetX.rgplugin 0.5.2
- Telegram: https://t.me/qgis_isolines/192
- Mastodon: https://en.osm.town/@Vaery35/117582299254472511
- X: https://x.com/Valery35/status/2119501622321848723
- ВК: https://vk.ru/wall-241229428_55 (запись без снимка, с карточкой выпуска GitHub)
- LinkedIn и Facebook - посты в лентах автора 8 ноября 2026 года
- Сайт informpp.ru - страница линейки `главная-страница/planetx`, в ленте обновлений RustPlanetX 0.5.2, Lite 0.25.0 и модуль 1.42.1 (planetx-scene, site/feed.json). Своей страницы у RustPlanetX нет, главная не менялась
- OSGeo Discourse: https://discourse.osgeo.org/t/155878/8 (9 ноября 2026 года, по слову автора «всюду, где имеет смысл»)
- Reddit r/rust и r/gis - публикует автор, тексты в файле постов
- Форум OSM - не публикуется, учётная запись отключена, данных OSM выпуск не касается
- linux.org.ru - не публикуется, пакет только для Windows
- Форум Rust - не публикуется, учётная запись заморожена
## Isoliner 5.13.61, 17.11.2026

- GitHub - https://github.com/Valery35/qgis-isoliner/releases/tag/5.13.61 (рабочий процесс по метке, архив grid_isolines.zip, sha256 af704feaa307b1c9e720ed35c15b856dbd1ae8de2e9aeaf688e11effaa890214)
- Dropbox - `ИИ\Isoliner\grid_isolines.zip`, файл сверен с выпуском по сумме
- Mastodon - https://en.osm.town/@Vaery35/117631807490585967
- Каталог QGIS - ждёт входа автора
- Сайт, Telegram, ВК, X, LinkedIn, Facebook - не сделаны
