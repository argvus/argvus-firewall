---
title: Tường lửa
description: Kiểm tra và điều khiển dịch vụ tường lửa ARGVUS.
---

ARGVUS Firewall quyết định kết nối nào từ máy tính khác được phép tới máy này. Cửa sổ, giao diện terminal và dòng lệnh dùng chung một bộ quy tắc.

## Cách mở

Mở **ARGVUS Firewall** từ menu ứng dụng, chạy `argvus firewall`, hoặc dùng trong Trung tâm Điều khiển: Quản trị hệ thống > Tường lửa > Mở ARGVUS Firewall. Không có tham số thì giao diện đã chọn trong Trung tâm Điều khiển > Giao diện > Kiểu ứng dụng > Giao diện ứng dụng > ARGVUS Firewall sẽ mở; mặc định là cửa sổ. Dùng `--gui` hoặc `--tui` để buộc mở một giao diện cụ thể. Khi không có màn hình, luôn mở giao diện terminal.

## Các trang

- **Tổng quan**: công tắc **Tường lửa**, **Khởi động cùng hệ thống**, **Hồ sơ bảo vệ** và **Các kết nối đến khác** (Chặn hoặc Cho phép), áp dụng khi không có quy tắc nào khớp.
- **Quy tắc**: các quy tắc của bạn, đọc từ trên xuống dưới. Quy tắc khớp đầu tiên sẽ quyết định.
- **Đang lắng nghe**: các chương trình đang chờ kết nối và ai có thể truy cập chúng.
- **Đã chặn**: các kết nối bị từ chối trong 24 giờ qua. Cần bật **Ghi lại kết nối bị chặn** ở trang Nâng cao, và trang này đọc nhật ký hệ thống nên người dùng phải được phép đọc nhật ký hệ thống (mặc định là các nhóm `wheel`, `adm` hoặc `systemd-journal`).
- **Nâng cao**: **Backend**, các tùy chọn bảo vệ, **Chia sẻ kết nối Internet**, **Giao diện ưa dùng**, và xuất/nhập cấu hình.

Các hồ sơ **Nhà**, **Mạng công cộng** và **Tùy chỉnh** chỉ điền các tùy chọn ở trang Nâng cao; chúng không được lưu.

Phím tắt: trong cửa sổ, Ctrl+1 đến Ctrl+5 chuyển trang, Ctrl+N tạo quy tắc, Ctrl+F tìm kiếm, Ctrl+S áp dụng và F5 bỏ thay đổi. Trong terminal, các phím 1 đến 5 chuyển trang, `n` tạo quy tắc, `/` tìm kiếm, `a` áp dụng, `u` bỏ thay đổi và `?` hiển thị trợ giúp.

## Tạo một quy tắc

Để chỉ cho phép mạng cục bộ truy cập cổng 8080:

1. Mở **Quy tắc** và chọn **Quy tắc mới**.
2. Đặt **Hành động** thành **Cho phép**.
3. Đặt **Giao thức** thành TCP.
4. Nhập `8080` vào **Cổng**.
5. Dưới **Ai được truy cập?**, chọn **Mạng cục bộ**.
6. Chọn **Lưu quy tắc**, rồi áp dụng thay đổi.

**Tên** là tùy chọn; khi để trống, các cổng được dùng làm tên. **Giao diện mạng** cũng là tùy chọn, ví dụ `eno1`, `wlan0` hoặc `virbr*`. Các mẫu dịch vụ như SSH hoặc Samba sẽ tự điền cổng. Cổng chấp nhận giá trị đơn lẻ và dải, ví dụ `80, 443, 5000-5010`. Mục **Ai được truy cập?** có các lựa chọn Bất kỳ ai, Mạng cục bộ, Bất kỳ ai (IPv4) và Chỉ các địa chỉ này, ví dụ `192.168.0.0/24, 10.0.0.5`. Quy tắc áp dụng cho cả IPv4 và IPv6, trừ Bất kỳ ai (IPv4) chỉ áp dụng cho IPv4.

## Ví dụ: chỉ cho phép SSH từ mạng cục bộ

1. Mở **Quy tắc** và chọn **Quy tắc mới** (`Ctrl+N` trong cửa sổ, `n` trong terminal).
2. Chọn dịch vụ có sẵn **SSH**, dịch vụ này điền TCP và cổng 22.
3. Ở **Hành động**, giữ **Cho phép**.
4. Ở **Ai được truy cập?**, chọn **Mạng cục bộ**.
5. Chọn **Lưu quy tắc**, rồi áp dụng thay đổi (`Ctrl+S` trong cửa sổ, `a` trong terminal).
6. Từ máy tính khác trong mạng cục bộ, chạy `ssh người-dùng@IP-của-máy-này`. Nếu kết nối được, chọn **Giữ** trong vòng 30 giây.

Nếu SSH dùng cổng khác, ví dụ 2222, hãy chọn **Tùy chỉnh** thay cho dịch vụ, đặt **Giao thức** TCP và **Cổng** `2222`, rồi kiểm tra bằng `ssh -p 2222`.

Để chỉ cho một mạng, chọn **Chỉ các địa chỉ này** và nhập `192.168.0.0/24` vào **Địa chỉ**.

## Áp dụng thay đổi an toàn

Thay đổi được giữ trong bản nháp cho đến khi bạn áp dụng. Khi tường lửa đang bật, quy tắc mới có hiệu lực ngay và bạn có 30 giây để giữ lại. Nếu không trả lời, hoặc chương trình bị đóng, các quy tắc trước đó sẽ quay lại và tệp cấu hình không thay đổi. Tệp chỉ được lưu sau khi bạn xác nhận. Thay đổi chỉ đổi tên quy tắc hoặc tắt một quy tắc sẽ không yêu cầu xác nhận. Khi tường lửa đang tắt, áp dụng chỉ lưu tệp.

## Chọn backend

Trong **Nâng cao**, **Backend** chọn chương trình nạp các quy tắc:

- **nftables** (khuyến nghị) giữ các quy tắc trong bảng riêng `inet argvus_firewall`.
- **iptables**, để tương thích, giữ các quy tắc trong các chuỗi có tên `ARGVUS-*`.

Khi chuyển đổi, các quy tắc được chuyển sang backend còn lại. Quy tắc của các chương trình khác, như Docker, libvirt hoặc VPN, không bị thay đổi. Chỉ dùng một tường lửa: nếu ufw hoặc firewalld đang hoạt động, ARGVUS sẽ hiển thị cảnh báo xung đột.

## Lệnh

- `argvus firewall` mở giao diện ưa dùng.
- `argvus firewall on [--yes]` bật tường lửa. Nếu không có `--yes`, lệnh sẽ hỏi có giữ các quy tắc hay không.
- `argvus firewall off` tắt tường lửa.
- `argvus firewall status [--json]` hiển thị trạng thái, backend và cảnh báo.
- `argvus firewall rules` liệt kê các quy tắc theo thứ tự được đọc.
- `argvus firewall apply TỆP [--yes]` nạp một tệp cấu hình và hỏi có giữ lại không.
- `argvus firewall export` in cấu hình ra.

Khi được hỏi trong terminal, hãy trả lời `y` hoặc `yes` trong vòng 30 giây. Nếu không có terminal và không có `--yes`, các quy tắc mới sẽ được hoàn lại. Thay đổi yêu cầu mật khẩu của bạn qua polkit; đọc trạng thái trong phiên cục bộ đang hoạt động thì không cần.

## Cấu hình và tệp

- `/etc/argvus/firewall/firewall.toml` là cấu hình đã lưu và là nguồn duy nhất của các quy tắc. Chỉnh sửa trong ứng dụng, hoặc xuất một bản sao, chỉnh sửa và nạp bằng `argvus firewall apply TỆP`.
- `argvus-firewall.service` nạp các quy tắc đã lưu khi khởi động, trước khi mạng hoạt động. Chỉ trình trợ giúp của nó, `/usr/lib/argvus-firewall/helper`, chạy với quyền root, thông qua polkit.
- `/var/lib/argvus-firewall/migration.json` giữ báo cáo nhập dữ liệu cho đến khi được bỏ qua.

## Nâng cấp từ phiên bản trước

Phiên bản trước (0.0.0) dùng `config.conf` và `rules.fw`. Khi khởi động hoặc lưu lần đầu với phiên bản này, nếu không có `firewall.toml`, ARGVUS sẽ nhập `config.conf` và các dòng `iptables ... INPUT ... ACCEPT` và `DROP` mà nó nhận diện được trong `rules.fw`.

- Các dòng không nhận diện được sẽ được liệt kê trong báo cáo nhập và không còn được chạy. Hãy tạo quy tắc tương đương nếu bạn cần.
- Các tệp gốc không bị thay đổi hay xóa.
- Những gì phiên bản cũ cho phép với mọi người sẽ trở thành một quy tắc cho bất kỳ địa chỉ IPv4 nào.
- Các cổng 80 và 443, mà phiên bản cũ để mở mà không hiển thị, sẽ trở thành một quy tắc hiển thị. Hãy xóa quy tắc này nếu máy tính không phải là máy chủ web.
- Các quy tắc do phiên bản cũ để lại sẽ được thay thế khi bạn bật tường lửa.

## Khắc phục sự cố

- **Mất truy cập sau khi áp dụng.** Đừng giữ các quy tắc đang chặn bạn: sau 30 giây, các quy tắc trước đó sẽ quay lại. Nếu bạn đã giữ và mất truy cập, hãy đăng nhập trực tiếp và chạy `argvus firewall off`, hoặc dùng công tắc **Tường lửa**.
- **Trạng thái "Đã bị thay đổi".** Một chương trình khác đã thay đổi các quy tắc. Hãy tắt rồi bật lại tường lửa để khôi phục.
- **Xung đột.** Có tường lửa khác đang hoạt động. Hãy tắt ufw hoặc firewalld để chỉ còn một.
- **Docker.** Các cổng do Docker công bố không đi qua các quy tắc này. Cảnh báo xuất hiện khi giao diện `docker0` tồn tại. Hãy giới hạn các cổng đó trong cài đặt của chính Docker.
- **Trang Đã chặn trống hoặc lỗi truy cập.** Bật **Ghi lại kết nối bị chặn**, cho phép người dùng của bạn đọc nhật ký hệ thống (mặc định là các nhóm `wheel`, `adm` hoặc `systemd-journal`), rồi đăng nhập lại.
- **Mọi thứ đều bị chặn.** Không đọc được cấu hình đã lưu, nên các quy tắc mặc định đang được dùng. Cảnh báo nêu lý do; hãy sửa hoặc lưu lại tệp.
