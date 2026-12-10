# Else yeniden yazımı — tasarım dokümanı

Tarih: 8 Aralık 2026
Durum: taslak, onay bekliyor
Görsel referans: uygulanan arayüz (`web/src/styles/` ve `web/tests/e2e/` görsel testleri). Bu arayüz, onaylanan demodan birebir aktarıldı. Demo dosyası 2026-12-10'da sahibin isteğiyle kaldırıldı. Bu doküman ile arayüz çelişirse **arayüz kazanır**; doküman düzeltilir.

## 1. Amaç

Roisey'in müşterilerle olan para ilişkisini, ortaklarla ücret paylaşımını, talepleri ve iş takibini tek, sade bir sistemde toplamak. Yeni sistem sıfırdan oluşturulmuş `theroisey/else` reposunda (`main`) boş geçmişle yazılır. Eski kod repoda değildir: yerelde `../else-legacy` klonunda (`legacy-final` etiketi) ve `../else-legacy-full.bundle` yedeğinde referans olarak durur. Eski veriler kayıpsız, kuruşu kuruşuna aktarılır.

Başarı ölçütü:
- Üç rol (Yönetici, Ortak, Müşteri) kendi panelini görür, başkasının verisini görmez.
- Eski veritabanındaki her müşteri, hizmet, borç, ödeme, iade ve ortak hareketi yeni sistemde aynı tutarlarla bulunur. Kontrol raporu sıfır fark gösterir.
- Görünüm demo ile birebir aynıdır.

## 2. Kapsam

**Var:**
- Müşteriler (yalnız ticari unvan).
- Hizmetler, aylık borç oluşturma, borç ve ödemeler, iadeler.
- Ortaklar ve ortak hesabı.
- Giderler.
- Talepler: mesajlaşma, dosya, atama, devretme, teslim ve onay.
- Görevler, hatırlatıcılar, tekrarlayan görevler.
- Kullanıcılar ve davet, "onun gözünden gör" önizleme, değişiklik geçmişi.
- Bugün ekranı, genel arama (⌘K), uygulama içi bildirim ve telefona bildirim (web push).
- Açık/koyu tema, 5 dil (TR, EN, RO, DE, FR).

**Yok:**
- Fiyat listeleri ve finans paneli.
- Takımlar.
- GA4/Meta/WooCommerce entegrasyonları ve MCP.
- Ekstre PDF.
- Otomatik yedek.
- Kur çevirisi.
- Ödeme yöntemi, ödeme referans numarası ve "kim tahsil etti" alanları.
- Hizmet türü listesi, müşteri etiketleri, müşteri web siteleri ve talepte iç not.
- Memnuniyet puanı, duyurular ve talep süre takibi.
- Bildirim e-postası. Sistem yalnızca giriş kodu e-postası gönderir.

## 3. Mimari

- **Repo:** `theroisey/else`, yalnız `main` dalı.
  - Repo sahibi tarafından silinip boş olarak yeniden oluşturuldu (8 Aralık 2026). Eski kodun son hali (`fd9327a`, `legacy-final`) yalnız yerelde durur: `../else-legacy` ve `../else-legacy-full.bundle`.
  - **Canlı imaj koruması:** yeniden yazım süresince CI, `ghcr.io/theroisey/else:latest` etiketini **yayınlamaz**. Geliştirme imajları yalnız `next-<sha>` etiketiyle yayınlanır. `latest` etiketine geçiş, aktarım raporu temiz çıktıktan ve kullanıcı açıkça onayladıktan sonra açılır. Böylece sunucu, geçiş gününe kadar eski imajı çalıştırmaya devam eder.
- **Backend:** Rust, `axum` + `tokio`, `rusqlite` (bundled, `backup` özelliği).
  - Tek ikili dosya. API'yi ve derlenmiş frontend dosyalarını aynı süreç sunar.
  - Arka plan işleri aynı süreçte çalışır: borç üretimi, tekrarlayan görev üretimi, talep otomatik onayı ve push gönderimi.
- **Veritabanı:** tek SQLite dosyası.
  - `STRICT` tablolar, yabancı anahtarlar açık, WAL modu, `synchronous=FULL`.
  - Yazmalar tek bağlantı üzerinden sıraya alınır. Okumalar için küçük bir bağlantı havuzu kullanılır.
  - Migration'lar numaralı, yalnız ekleme yapan SQL dosyalarıdır. Uygulanmış bir migration değiştirilmez.
- **Frontend:**
  - React + TypeScript + Vite, TanStack Query ve React Router.
  - i18n sözlükleri dosya olarak tutulur.
  - Yazı tipleri (Jost, Cormorant Garamond) ve Font Awesome (yalnız free-solid) projenin içinde barındırılır. Dışarıdan font yüklenmez.
- **Dosyalar:** veri klasöründe `files/<ilk-2-hex>/<sha256>` yolunda dosya olarak tutulur. Veritabanında yalnız meta bilgi durur.
- **Kurulum:**
  - Tek Docker imajı ve tek `docker compose` servisi.
  - Tek veri volume'u `/data`: `else.db` ve `files/`.
  - Ortam değişkenleri: SMTP ayarları, kamu URL'si (Origin kontrolü için) ve VAPID anahtarları (yoksa ilk açılışta üretilip `/data` altına yazılır).
- **Elle yedek komutu:** `else backup <hedef>` SQLite online backup ile veritabanının, ardından `files/` klasörünün kopyasını alır. Otomatik yedek yoktur (kullanıcı kararı).
- **CI:** üç adım.
  1. Test: `cargo test`, `cargo clippy`, frontend `typecheck` + `test` + `build`.
  2. İmaj derleme.
  3. Yayın: `main` dalında GHCR'a gönderim.
- **AGENTS.md:** kısa tutulur, bir sayfayı geçmez.

## 4. Roller ve görünürlük

Her korumalı istek, oturumu ve kullanıcının güncel rolünü veritabanından yeniden okur. Görünürlük her sorguda SQL koşulu olarak uygulanır; frontend'deki gizleme yalnızca görünüm içindir.

| | Yönetici | Ortak | Müşteri |
|---|---|---|---|
| Müşteriler | hepsi | ortak olduğu hizmeti bulunan müşteriler (yalnız ad) | kendi firması |
| Hizmetler | hepsi | yalnız kendi ortak olduğu hizmetler | kendi hizmetleri (ortak payı gizli) |
| Borç ve ödemeler | hepsi | yalnız kendi hizmetlerinin borç ve ödemeleri | kendi borç ve ödemeleri |
| Ortak hesabı | hepsi | yalnız kendisi | yok |
| Giderler | hepsi | yok | yok |
| Talepler | hepsi | kendi müşterilerinin tüm talepleri | firmasının talepleri |
| Görevler ve hatırlatıcılar | hepsi | kendisine atananlar ve kendi müşterilerine bağlı olanlar | yok |
| Kullanıcılar, değişiklik geçmişi, ayarlar | evet | yalnız kendi ayarları | yalnız kendi ayarları |

Ek kurallar:
- Yazılımcılar Yönetici rolündedir; ayrı bir yazılım ekibi rolü yoktur. Taleplerde "Yazılım ekibi" alıcısı, tüm yöneticiler demektir.
- Bir müşteri firmasında birden fazla kullanıcı olabilir. Hepsi aynı firmanın verisini görür.
- **Onun gözünden gör:** Yönetici, başka bir kullanıcının panelini **salt okunur** açar. Bu modda tüm yazma istekleri sunucuda reddedilir. Mod, oturumda tutulan bir alandır; URL'den gelmez.
- Kullanıcı durumları: `invited`, `active`, `disabled`. Pasif kullanıcının oturumları hemen geçersiz olur.

## 5. Giriş

- E-posta + 6 haneli tek kullanımlık kod. Şifre yoktur.
- Kod 10 dakika geçerlidir. En fazla 5 yanlış deneme yapılabilir. E-posta ve IP başına gönderim sınırı vardır. Kod veritabanında yalnız hash olarak durur.
- Kayıtlı olmayan bir e-posta için de aynı "kod gönderildi" cevabı döner, böylece kayıtlı adresler dışarıdan anlaşılamaz.
- Oturum: `HttpOnly`, `Secure`, `SameSite=Lax` çerez, 30 gün kayan süre. Sunucuda yalnız token hash'i tutulur.
- CSRF:
  - Her yazma isteği oturuma bağlı bir `X-CSRF` başlığı taşır.
  - `Origin` başlığı yapılandırılmış kamu URL'si ile birebir eşleşmelidir.
- **Davet:**
  - Yönetici kullanıcıyı oluşturur: ad, e-posta, rol ve müşteri rolü için firma.
  - Kullanıcı `invited` durumunda başlar, ilk başarılı girişte `active` olur.
  - Davet ayrı bir e-posta değildir. Kullanıcı giriş ekranına e-postasını yazdığında kod alır.
- E-posta gönderimi SMTP ile yapılır (mevcut Stalwart relay kullanılabilir). Gönderilemeyen kod için kullanıcıya genel bir hata gösterilir.

## 6. Para modeli

### 6.1 Kurallar
- Tutarlar para biriminin en küçük biriminde (kuruş/cent) `INTEGER` olarak tutulur. Kayan nokta kullanılmaz.
- **Para birimleri:**
  - Seçilebilenler: EUR, USD, TRY, GBP.
  - JPY ve KWD eski veride varsa okunur ve gösterilir; ondalık basamak sayısı `currencies` tablosundan gelir.
- Para birimleri hiçbir yerde toplanmaz ve çevrilmez. Toplamlar her para birimi için ayrı satırda gösterilir.
- Ödemeler, iadeler, ortak hareketleri ve hizmet fiyat geçmişi silinmez ve değiştirilmez. Düzeltme yalnızca yeni kayıtla yapılır: iade, ters ortak hareketi veya borç iptali.
- Çift tıklama koruması:
  - Her yazma formu, istemcide üretilen bir `request_id` (UUID) gönderir.
  - Aynı `request_id` ikinci kez gelirse, ilk işlemin sonucu döner.

### 6.2 Hizmet
- Alanlar: müşteri, ad (serbest metin), sıklık (`once` / `monthly`), başlangıç tarihi, isteğe bağlı bitiş tarihi, durum (`active` / `paused` / `ended`).
- **Fiyat geçmişi** (`service_terms`): `effective_from`, `amount`, `currency`, `partner_id` (boş olabilir) ve `partner_share`.
  - `partner_share` ≤ `amount` olmalıdır.
  - Fiyat değişince yeni bir satır eklenir ve belirtilen tarihten itibaren geçerli olur. Daha önce oluşmuş borçlar değişmez.
- Para birimi hizmet boyunca sabittir.

### 6.3 Borç (charge)
- **Aylık hizmet:**
  - Her ayın 1'inde, o ay geçerli olan fiyatla otomatik oluşur.
  - Vade aynı gündür.
  - `(service_id, period)` benzersizdir. Üretim idempotenttir: sunucu kapalı kaldıysa, açılışta eksik aylar tamamlanır.
- **Tek seferlik hizmet:** başlangıç tarihinde bir kez borç oluşur.
- Duraklatılmış veya bitmiş hizmet borç üretmez.
- **Elle borç:** müşteri, açıklama, tutar, para birimi ve vade.
- Borç, oluştuğu andaki fiyat koşullarını kopyalar: `amount`, `currency`, `partner_id`, `partner_share`. Sonraki fiyat değişikliği eski borcu etkilemez.
- **Durum** saklanmaz, hesaplanır:
  - `cancelled`: iptal edilmiş.
  - `paid`: kalan = 0.
  - `partial`: ödenen > 0.
  - `overdue`: vade < bugün.
  - `pending`: diğer durumlar.
- **İptal:** yalnızca net ödemesi 0 olan borç iptal edilebilir.

### 6.4 Ödeme ve iade
- **Ödeme:** borca bağlıdır ve tarih ile tutar taşır. Tutar kalan borcu aşamaz. Tarih bugünden ileri olamaz.
- **İade:** bir ödemeye bağlıdır ve tarih, tutar ile zorunlu bir sebep taşır. Tutar, o ödemenin iade edilmemiş kısmını aşamaz.
- Net ödenen = ödemeler − iadeler.

### 6.5 Ortak hesabı
- **Ortağın kazancı**, borç bazında ve **kümülatif** hesaplanır. Bu formül eski sistemle (`allocation::position`) birebir aynı yuvarlamayı verir:
  ```
  roisey_payi_toplam = yarim_yukari(net_odenen × (amount − partner_share) / amount)
  ortak_kazanci      = net_odenen − roisey_payi_toplam
  ```
  - Hareket listesinde her ödeme veya iade, kazançtaki değişim (fark) olarak gösterilir.
  - Ara değerler 128 bit tamsayıyla, taşma kontrollü hesaplanır.
- **Ortak hareketleri** (`partner_moves`):
  - Yön: `roisey_to_partner` veya `partner_to_roisey`.
  - Alanlar: tarih, tutar, para birimi, isteğe bağlı not.
- **Bakiye**, her para birimi için ayrı:
  ```
  bakiye = kazanç − roisey_to_partner + partner_to_roisey
  ```
  - Pozitifse Roisey ortağa borçludur, negatifse ortak Roisey'e borçludur, 0 ise "Hesap denk".
- İade, kümülatif formül sayesinde ortağın kazancından kendiliğinden düşer.

## 7. Talepler

- **Numara:** 1000'den başlayan artan sayı. Eski talepler kendi sıralarıyla bu numaraları alır.
- **Açan:** müşteri, ortak veya yönetici.
- **Alıcı:**
  - `dev`: Yazılım ekibi.
  - `partner`: yalnızca o müşteriyle ortak hizmeti olan ortaklar seçilebilir.
- **Alanlar:**
  - Müşteri, başlık ve açıklama.
  - Tür: Hata / Değişiklik / Yeni iş / Reklam / Soru.
  - Öncelik: Normal / Acil.
  - Dosyalar.
- **Durumlar:** `new` → `review` → `working` → `approval` → `done`. Ek durumlar: `info` (bilgi bekleniyor) ve `cancelled`.
- **Akış:**
  - Talep dizisinde mesajlar, sistem satırları ve teslimler bulunur. Her mesaja dosya eklenebilir.
  - Yönetici, `dev` talebini bir yöneticiye atar. Atanan kişinin görev listesinde talebe bağlı bir görev otomatik oluşur.
  - **Devretme:** Ortak talebi Yazılım ekibine, Yönetici talebi bir ortağa devredebilir.
  - **Teslim:** atanan kişi açıklama ve dosya ile teslim eder, talep `approval` durumuna geçer.
  - Talebi açan taraf **Onayla** derse talep `done` olur. **Revizyon iste** derse (sebep zorunlu) talep `working` durumuna döner.
  - **Otomatik onay:** `approval` durumunda 7 gün cevap gelmezse talep `done` olur. Süre ayarlardan değiştirilebilir.
- **Dosyalar:**
  - Dosya başına en fazla 25 MB.
  - İzin verilen türler: PNG, JPEG, WebP, GIF, PDF, DOCX, XLSX, PPTX, TXT, CSV, ZIP, MP4, MOV, WebM ve SVG.
  - Tür, uzantıya değil dosyanın içeriğine bakılarak doğrulanır.
  - SVG ve diğer tüm dosyalar `Content-Disposition: attachment`, `X-Content-Type-Options: nosniff` ve sıkı CSP başlıklarıyla sunulur.
  - Talebe eklenen dosyalar müşteri sayfasındaki Dosyalar sekmesinde de listelenir.
- **Bildirim:** yeni talep, yeni mesaj, teslim, onay, revizyon ve atama olaylarında. Kim bildirim alır:
  - Müşteriler: yalnız kendi firmasının talepleri için.
  - Ortaklar: kendi müşterilerinin talepleri için.
  - Yöneticiler: `dev` talepleri ve kendilerine atananlar için.
  - Kanallar: uygulama içi ve, kullanıcı açtıysa, telefona bildirim (web push). E-posta gönderilmez.

## 8. Görevler, hatırlatıcılar, tekrarlayan görevler

- **Görev:**
  - Alanlar: başlık, isteğe bağlı müşteri, atanan kişi (Yönetici veya Ortak), son tarih, grup (serbest metin) ve tamamlandı bilgisi.
  - Varsa bağlı talep de tutulur. Talebe bağlı görev, talep `done` olunca kendiliğinden tamamlanır.
- **Hatırlatıcı:** metin, zaman, sahibi ve isteğe bağlı müşteri. Zamanı gelince sahibine bildirim gider.
- **Tekrarlayan görev:**
  - Alanlar: başlık, atanan kişi, isteğe bağlı müşteri, kural ve sonraki tarih.
  - Kural: her gün / her hafta (gün seçilir) / her ay (ayın günü seçilir), aralık 1–365.
  - Zamanı gelince normal bir görev üretir. Üretim idempotenttir.
- Müşteri rolü bu bölümü hiç görmez.

## 9. Diğer ekranlar

- **Bugün ekranı:** demo ile aynı, rol bazlı.
  - Yönetici: üst kartlar (her para birimi için ayrı), vadesi geçen ödemeler, cevap bekleyen talepler, bugünkü görevler ve hatırlatıcılar.
  - Ortak: kendi bakiyesi, kendi müşterilerinin talepleri ve kendi görevleri.
  - Müşteri: borç özeti ve talepleri.
- **Genel arama (⌘K):** müşteri, talep ve görev arar. Sonuçlar, kullanıcının görünürlük kurallarına göre süzülür.
- **Değişiklik geçmişi:** her yazma işlemi aynı veritabanı işlemi (transaction) içinde bir kayıt bırakır: kim, ne zaman, hangi kayıt ve sabit bir olay türü. Serbest metin, dosya içeriği veya giriş kodu bu kayda yazılmaz. Okuma işlemleri kayıt bırakmaz.
- **Ayarlar:** tema (sistem / açık / koyu), dil, telefona bildirim aç/kapat. Yönetici ayrıca otomatik onay süresini ayarlar.
- **Mobil:** demo ile aynı. Dar ekranda alt menü çıkar, tablolar kart görünümüne geçer.

## 10. Görsel tasarım

Uygulanan arayüz (demodan aktarıldı) bağlayıcıdır:
- Renk tokenları (açık ve koyu), yazı tipleri ve boyutları.
- Butonlar, açılır menü (özel listbox, klavye desteği), radyo ve onay kutuları.
- Dialog'lar, tablolar, durum rozetleri, toast'lar.
- Açılış animasyonu, sayfa geçiş animasyonu ve giriş ekranı çizimi.
  - Kalkan, anahtar ve tüy kalem, defne dalları, yıldızlar ve R logosu.
  - Sol taraftaki gradient yalnız açık temada vardır.

Kurallar:
- Animasyonlar yalnızca yeni sayfaya geçişte oynar; yeniden çizimde tekrar oynamaz.
- `prefers-reduced-motion` açıksa animasyonlar kapanır ve içerik görünür kalır.
- Kontrast eşikleri: metin için ≥ 4.5, ikon için ≥ 3. Bu eşikler otomatik testte iki temada da kontrol edilir.
- Resmi R logosunun SVG geometrisi aynen kullanılır.

## 11. Veri modeli (özet)

```
currencies(code PK, exponent)
users(id, email UNIQUE, name, role[admin|partner|client], client_id?, status, locale, theme, created_at)
sessions(id, user_id, token_hash, csrf, view_as_user_id?, expires_at)
otp_challenges(id, email, code_hash, attempts, expires_at)
clients(id, name, archived_at?, created_at)
services(id, client_id, name, frequency, start_date, end_date?, status, created_at)
service_terms(id, service_id, effective_from, amount, currency, partner_id?, partner_share)  -- yalnız ekleme
charges(id, client_id, service_id?, period?, description, due_date, amount, currency,
        partner_id?, partner_share, cancelled_at?, created_at)  UNIQUE(service_id, period)
payments(id, charge_id, paid_on, amount, created_by, created_at)          -- yalnız ekleme
refunds(id, payment_id, refunded_on, amount, reason, created_by, created_at)  -- yalnız ekleme
partner_moves(id, partner_id, direction, moved_on, amount, currency, note, created_by, created_at)  -- yalnız ekleme
expenses(id, title, category, client_id?, amount, currency, expense_date, paid, created_at)
requests(id, number UNIQUE, client_id, opened_by, target[dev|partner], partner_id?, assignee_id?,
         title, type, priority, status, created_at, updated_at)
request_items(id, request_id, kind[message|system|delivery], author_id?, body, delivery_result?, created_at)
files(id, sha256, name, mime, size, client_id, request_item_id?, uploaded_by, created_at)
tasks(id, title, client_id?, assignee_id, due_date?, group_name, done_at?, request_id?, created_at)
reminders(id, text, at, owner_id, client_id?, done_at?)
recurring_tasks(id, title, assignee_id, client_id?, freq, interval, weekday?, monthday?, next_date, active)
notifications(id, user_id, kind, ref, read_at?, created_at)
push_subscriptions(id, user_id, endpoint, keys, created_at)
audit(id, actor_id?, view_as?, action, entity, entity_id, at)
idempotency(request_id PK, user_id, response, created_at)
settings(key PK, value)
import_log(...)  -- aktarım raporu
```

Tetikleyiciler (trigger):
- `payments`, `refunds`, `partner_moves` ve `service_terms` için UPDATE ve DELETE engellenir.
- Ödeme tutarı kalan borcu, iade tutarı ödemenin iade edilmemiş kısmını aşamaz. Bu kural uygulama katmanına ek olarak veritabanında da korunur.

## 12. Eski veriden aktarım

### 12.1 İlkeler
- **Komut:** `else import --from <eski.db> --data <yeni-veri-klasörü>`.
- Eski veritabanı `mode=ro&immutable=1` ile açılır. Kaynak dosyaya hiçbir şey yazılmaz.
- Hedef veritabanı boş değilse aktarım reddedilir.
- Aktarım tek bir transaction içinde çalışır: ya hepsi aktarılır ya hiçbiri.
- **Kontrol raporu** (`import-report.md` ve `import_log` tablosu) fark gösterirse komut hata koduyla biter. Yeni sistem, rapor temiz olana kadar devreye alınmaz.
- Eski veritabanı dosyası arşiv olarak dokunulmadan saklanır.
- Aktarım, gerçek müşteri verisiyle ilk kez çalıştırılmadan önce, sentetik bir eski-şema veritabanıyla test edilir.

### 12.2 Eşleme

| Eski | Yeni | Not |
|---|---|---|
| `users` | `users` (admin) | Personelin hepsi Yönetici olur. `disabled` korunur. Şifre hash'leri alınmaz. |
| `commercial_partners` | `users` (partner, `invited`) | E-posta yoksa yer tutucu e-posta atanır ve kişi raporda listelenir. Yönetici gerçek e-postayı girip davet eder. Arşivlenmiş ortak `disabled` olur. |
| `clients` | `clients` | Ad: `legal_name` doluysa o, değilse `name`. Arşiv durumu korunur. |
| `client_contacts` | — | Raporda listelenir. Müşteri kullanıcısı olarak davet etmek yöneticinin kararıdır. |
| `service_agreements` | `services` | `title` hizmetin adı olur. Durum eşlemesi: `active`→active, `paused`→paused, `cancelled`/`expired`→ended. |
| `agreement_versions` | `service_terms` | `partner_share = amount − roise_share`. |
| `collections` | `charges` | Tutar, para birimi, vade, iptal ve açıklama korunur. `billing_periods` bağlantısı varsa: hizmet, dönem ve o dönemin sürüm koşulları kopyalanır. |
| `billing_periods.voided_at` | `charges.cancelled_at` | |
| `payments` | `payments` | Tarih ve tutar korunur. |
| `payments.collector='partner'` | `payments` + `partner_moves(roisey_to_partner)` | Aynı tutar ve tarih. Para ortakta kaldığı için bakiye aynı çıkar. |
| `payments.collector IS NULL` | `payments` | Roisey'e ödenmiş sayılır. Raporda "tahsil eden bilinmiyor" listesinde gösterilir. |
| `payment_reversals` | `refunds` | Sebep korunur. |
| `internal_settlements` | `partner_moves` | `partner_to_roise`→`partner_to_roisey`. Ortak, dönemin sürüm koşullarından bulunur. |
| `allocation_policy='contractual'` | — | Yeni sistemde bu seçenek yok. Etkilenen her dönem raporda ayrıca listelenir ve bakiye farkı gösterilir. Bu kayıtlar için kullanıcıyla birlikte karar verilir. |
| `expenses` + `expense_categories` | `expenses` | `paid = paid_minor = amount_minor`. Kısmi ödenmiş ve iptal edilmiş giderler raporda listelenir. İptaller aktarılmaz, arşivde kalır. |
| `tasks` | `tasks` | `done`→tamamlandı. `cancelled` aktarılmaz, raporda sayılır. Grup adı, bağlı plan veya kilometre taşı başlığından türetilir. |
| `reminders` | `reminders` | `pending` olanlar ve tamamlananlar aktarılır. |
| `recurring_tasks` + güncel sürüm | `recurring_tasks` | Yalnız `active` ve `paused` olanlar. |
| `technical_requests` | `requests` (target=dev) | Durum eşlemesi: new→new, accepted→review, in_progress→working, delivered→approval, revision_requested→working, approved→done, rejected/cancelled→cancelled. Kategoriler 5 türe eşlenir. Öncelik: high/critical→Acil. |
| `request_events`, `request_deliveries`, `delivery_reviews` | `request_items` | Sıra korunur. Yorumlar mesaj olur, durum olayları sistem satırı olur, teslimler ve sonuçları teslim olarak gelir. |
| `request_evidence` | `files` | BLOB'lar dosya olarak yazılır ve sha256 doğrulanır. |
| Diğer tüm tablolar | — | Aktarılmaz, arşivde kalır. Bunlar: oturumlar, yetkiler, takımlar, fiyat listeleri, entegrasyonlar, MCP, eski bildirimler, eski değişiklik geçmişi. |

### 12.3 Kontrol (fark = 0 olmalı)
- **Her müşteri ve her para birimi için:**
  - Toplam borç, iptal edilen toplam.
  - Ödenen toplam, iade toplamı, kalan toplam.
  - Borç, ödeme ve iade sayıları.
- **Her borç için:** eski `paid_minor` = yeni net ödenen.
- **Her ortak ve her para birimi için:** yeni bakiye, eski sistemin `allocation::position` formülüyle hesaplanan değerin işaret çevrilmiş hali ile aynı olmalıdır (`−remaining_to_roise`). İstisnalar:
  - `contractual` dönemler.
  - Tahsil edeni bilinmeyen ödemeler.

  Bu istisnalar ayrı bir başlıkta, gerekçeleriyle listelenir.
- **Giderler:** her para birimi için toplam tutar ve toplam ödenen.
- **Talepler:** talep, öğe ve dosya sayıları. Her dosyanın sha256 değeri.

## 13. Test stratejisi

- **Rust birim testleri:**
  - Para hesapları: ortak kazancı yuvarlaması, kümülatif iade, taşma.
  - Borç üretimi: ay geçişleri, fiyat değişikliği, duraklatma, kaçırılmış aylar.
  - Görünürlük süzgeçleri, her rol için.
- **API entegrasyon testleri:** gerçek SQLite (geçici dosya) üzerinde, üç rolün yetki sınırları dahil. Kontrol edilenler:
  - Başka bir müşterinin kaydına erişim → 404.
  - "Gözünden gör" modunda yazma → 403.
- **Aktarım testi:** eski şemanın migration'larıyla oluşturulan sentetik bir veritabanı kullanılır. İçinde kısmi ödeme, iade, ortak tahsilatı, iç transfer, `contractual` dönem ve bilinmeyen tahsil eden bulunur. Rapor sıfır farkla çıkmalıdır.
- **Frontend:**
  - Bileşen testleri.
  - Playwright ile üç rolde ana akışlar.
  - İki temada kontrast denetimi.

## 14. Teslim sırası (yüksek seviye)

1. Yeni proje iskeleti, `latest` yayınlamayan CI ve Docker. Veritabanı şeması ve migration'lar.
2. Giriş: e-posta kodu, oturum ve CSRF. Kullanıcılar ve davet.
3. Müşteriler, hizmetler, borç üretimi, ödeme ve iade.
4. Ortak hesabı. Giderler.
5. Talepler, dosyalar, bildirimler ve web push.
6. Görevler, hatırlatıcılar ve tekrarlayan görevler.
7. Bugün ekranı, arama, değişiklik geçmişi, "gözünden gör", ayarlar ve 5 dil.
8. Frontend'in demo ile birebir eşlenmesi.
9. Aktarım aracı ve kontrol raporu.
10. Sentetik veriyle tam prova, ardından gerçek yedekle kuru çalıştırma.

Ayrıntılı uygulama planı bu doküman onaylandıktan sonra ayrı bir dosyada yazılır.

## 15. Açık konular

- **Ortakların e-posta adresleri:** eski sistemde yok. Aktarımdan sonra yönetici girer.
- **`contractual` dönemler:** gerçek veride varsa, nasıl ele alınacakları kullanıcıyla kararlaştırılır.
- **Sunucu ve alan adı:** yeni sistemin hangi adreste yayınlanacağı. Yayına alma ayrıca onay gerektirir.
- **Çeviriler:** TR dışındaki 4 dilin metinleri ilk sürümde makine destekli hazırlanır, kullanıcı gözden geçirir.
