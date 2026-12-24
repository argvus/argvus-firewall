---
title: Güvenlik Duvarı
description: ARGVUS güvenlik duvarı hizmetini inceleyin ve kontrol edin.
---

ARGVUS Firewall, diğer bilgisayarlardan gelen hangi bağlantıların bu bilgisayara ulaşabileceğini belirler. Pencere, terminal arayüzü ve komut satırı aynı kuralları kullanır.

## Açma

**ARGVUS Firewall**'u uygulama menüsünden açın, `argvus firewall` komutunu çalıştırın ya da Kontrol Merkezi'nde Sistem Yönetimi > Güvenlik Duvarı > ARGVUS Firewall'u Aç seçeneğini kullanın. Seçenek vermeden çalıştırıldığında Kontrol Merkezi > Görünüm > Uygulama Stili > Uygulama Arayüzleri > ARGVUS Firewall bölümünde seçilen arayüz açılır; varsayılan penceredir. `--gui` veya `--tui` ile birini zorlayabilirsiniz. Ekran yoksa her zaman terminal arayüzü açılır.

## Sayfalar

- **Genel Bakış**: **Güvenlik Duvarı** anahtarı, **Sistemle birlikte başlat**, **Koruma profili** ve hiçbir kural eşleşmediğinde geçerli olan **Diğer gelen bağlantılar** (Engelle veya İzin ver).
- **Kurallar**: Kurallarınız, yukarıdan aşağıya okunur. İlk eşleşen kural karar verir.
- **Dinleyenler**: Bağlantı bekleyen programlar ve bunlara kimin erişebileceği.
- **Engellenenler**: Son 24 saatte reddedilen bağlantılar. Gelişmiş sayfasında **Engellenen bağlantıları kaydet** açık olmalıdır ve bu sayfa sistem günlüğünü okur; bu yüzden kullanıcınızın sistem günlüğünü okuma iznine sahip olması gerekir (varsayılan olarak `wheel`, `adm` veya `systemd-journal` grupları).
- **Gelişmiş**: **Arka uç**, koruma seçenekleri, **İnternet bağlantısını paylaş**, **Tercih edilen arayüz** ve yapılandırmanın dışa ve içe aktarılması.

**Ev**, **Herkese açık ağ** ve **Özel** profiller yalnızca Gelişmiş sayfasındaki seçenekleri doldurur; kaydedilmezler.

Kısayollar: Pencerede Ctrl+1 ile Ctrl+5 sayfa değiştirir, Ctrl+N yeni kural oluşturur, Ctrl+F arar, Ctrl+S uygular ve F5 vazgeçer. Terminalde 1 ile 5 tuşları sayfa değiştirir, `n` yeni kural oluşturur, `/` arar, `a` uygular, `u` vazgeçer ve `?` yardımı gösterir.

## Kural oluşturma

Yalnızca yerel ağa 8080 numaralı bağlantı noktasını açmak için:

1. **Kurallar**'ı açın ve **Yeni kural**'ı seçin.
2. **Eylem**'i **İzin ver** olarak ayarlayın.
3. **Protokol**'ü TCP olarak ayarlayın.
4. **Bağlantı noktaları**'na `8080` yazın.
5. **Kim erişebilir?** altında **Yerel ağ**'ı seçin.
6. **Kuralı kaydet**'i seçin, ardından değişiklikleri uygulayın.

**Ad** isteğe bağlıdır; boş bırakılırsa bağlantı noktaları ad olarak kullanılır. **Arayüz** de isteğe bağlıdır; örneğin `eno1`, `wlan0` veya `virbr*`. SSH veya Samba gibi hizmet ön ayarları bağlantı noktalarını sizin yerinize doldurur. Bağlantı noktalarına tek değer ya da aralık yazılabilir, örneğin `80, 443, 5000-5010`. **Kim erişebilir?** seçeneğinde Herkes, Yerel ağ, Herkes (IPv4) ve Yalnızca bu adresler bulunur; örneğin `192.168.0.0/24, 10.0.0.5`. Kural IPv4 ve IPv6 için geçerlidir; yalnızca Herkes (IPv4) IPv4 için geçerlidir.

## Örnek: SSH'a yalnızca yerel ağdan izin vermek

1. **Kurallar**'ı açın ve **Yeni kural**'ı seçin (pencerede `Ctrl+N`, terminalde `n`).
2. Hazır **SSH** hizmetini seçin. TCP ve 22. port otomatik dolar.
3. **Eylem** alanında **İzin ver** seçili kalsın.
4. **Kim erişebilir?** alanında **Yerel ağ**'ı seçin.
5. **Kuralı kaydet**'i seçin ve değişiklikleri uygulayın (pencerede `Ctrl+S`, terminalde `a`).
6. Yerel ağdaki başka bir bilgisayardan `ssh kullanici@bu-bilgisayarin-IP` komutunu çalıştırın. Bağlantı çalışırsa 30 saniye içinde **Koru**'yu seçin.

SSH başka bir port kullanıyorsa, örneğin 2222, hizmet yerine **Özel**'i seçin; **Protokol** TCP, **Portlar** `2222` olsun ve `ssh -p 2222` ile deneyin.

Yalnızca bir ağa izin vermek için **Yalnızca bu adresler**'i seçin ve **Adresler** alanına `192.168.0.0/24` yazın.

## Değişiklikleri güvenle uygulama

Değişiklikler, siz uygulayana kadar taslakta kalır. Güvenlik duvarı açıkken yeni kurallar hemen devreye girer ve bunları tutmak için 30 saniyeniz olur. Yanıt verilmezse veya program kapanırsa önceki kurallar geri gelir ve yapılandırma dosyası değişmez. Dosya yalnızca onayladıktan sonra kaydedilir. Yalnızca bir kuralın adını değiştiren ya da bir kuralı devre dışı bırakan değişiklik onay istemez. Güvenlik duvarı kapalıyken uygulamak yalnızca dosyayı kaydeder.

## Arka ucu seçme

**Gelişmiş**'te **Arka uç**, kuralları yükleyen programı seçer:

- **nftables** (önerilen) kuralları kendi tablosunda, `inet argvus_firewall` içinde tutar.
- **iptables**, uyumluluk için kuralları `ARGVUS-*` adlı zincirlerde tutar.

Değiştirildiğinde kurallar diğer arka uca taşınır. Docker, libvirt veya VPN gibi diğer programların kuralları değişmez. Yalnızca bir güvenlik duvarı kullanın: ufw veya firewalld etkinse ARGVUS bir çakışma uyarısı gösterir.

## Komutlar

- `argvus firewall` tercih edilen arayüzü açar.
- `argvus firewall on [--yes]` güvenlik duvarını açar. `--yes` verilmezse kuralları tutup tutmayacağınızı sorar.
- `argvus firewall off` güvenlik duvarını kapatır.
- `argvus firewall status [--json]` durumu, arka ucu ve uyarıları gösterir.
- `argvus firewall rules` kuralları okunma sırasına göre listeler.
- `argvus firewall apply DOSYA [--yes]` bir yapılandırma dosyasını yükler ve tutup tutmayacağınızı sorar.
- `argvus firewall export` yapılandırmayı yazdırır.

Bir terminalde sorulduğunda 30 saniye içinde `y` veya `yes` yanıtı verin. Terminal yoksa ve `--yes` verilmemişse yeni kurallar geri alınır. Değişiklikler polkit üzerinden parolanızı ister; etkin yerel bir oturumda durumu okumak ise parola istemez.

## Yapılandırma ve dosyalar

- `/etc/argvus/firewall/firewall.toml` kaydedilmiş yapılandırmadır ve kuralların tek kaynağıdır. Uygulamadan düzenleyin ya da bir kopyasını dışa aktarıp düzenleyin ve `argvus firewall apply DOSYA` ile yükleyin.
- `argvus-firewall.service`, ağ açılmadan önce, açılışta kaydedilmiş kuralları yükler. Yalnızca yardımcısı `/usr/lib/argvus-firewall/helper`, polkit üzerinden root olarak çalışır.
- `/var/lib/argvus-firewall/migration.json`, kapatılana kadar içe aktarmanın raporunu tutar.

## Önceki sürümden yükseltme

Önceki sürüm (0.0.0) `config.conf` ve `rules.fw` dosyalarını kullanıyordu. Bu sürümle ilk başlatmada ya da kaydetmede, `firewall.toml` yoksa ARGVUS, `config.conf` dosyasını ve `rules.fw` içindeki tanıdığı `iptables ... INPUT ... ACCEPT` ve `DROP` satırlarını içe aktarır.

- Tanınmayan satırlar içe aktarma raporunda listelenir ve artık çalıştırılmaz. Gerekirse eşdeğer kurallar oluşturun.
- Özgün dosyalar değiştirilmez veya silinmez.
- Önceki sürümün herkese açık bıraktığı her şey, herhangi bir IPv4 adresi için bir kurala dönüşür.
- Önceki sürümün göstermeden açık bıraktığı 80 ve 443 numaralı bağlantı noktaları görünür bir kurala dönüşür. Bu bilgisayar bir web sunucusu değilse kuralı kaldırın.
- Önceki sürümün bıraktığı kurallar, güvenlik duvarını açtığınızda değiştirilir.

## Sorun giderme

- **Uyguladıktan sonra erişim kesildi.** Sizi engelleyen kuralları tutmayın: 30 saniye sonra önceki kurallar geri gelir. Kuralları tuttuysanız ve erişiminizi kaybettiyseniz yerel olarak oturum açın ve `argvus firewall off` komutunu çalıştırın ya da **Güvenlik Duvarı** anahtarını kullanın.
- **"Değiştirildi" durumu.** Başka bir program kuralları değiştirdi. Geri yüklemek için güvenlik duvarını kapatıp yeniden açın.
- **Çakışma.** Başka bir güvenlik duvarı etkin. Yalnızca biri kalacak şekilde ufw veya firewalld'yi devre dışı bırakın.
- **Docker.** Docker'ın yayımladığı bağlantı noktaları bu kurallardan geçmez. Uyarı, `docker0` arayüzü var olduğu sürece görünür. Bu bağlantı noktalarını Docker'ın kendi ayarlarında kısıtlayın.
- **Engellenenler sayfası boş ya da erişim hatası.** **Engellenen bağlantıları kaydet** seçeneğini açın, kullanıcınıza sistem günlüğünü okuma izni verin (varsayılan olarak `wheel`, `adm` veya `systemd-journal` grupları) ve yeniden oturum açın.
- **Her şey engellendi.** Kaydedilmiş yapılandırma okunamadığı için varsayılan kurallar kullanılıyor. Uyarı nedeni gösterir; dosyayı düzeltin ya da yeniden kaydedin.
