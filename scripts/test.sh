#!/bin/bash

mkdir -p results
exec > >(tee "results/test-$(date +%Y-%m-%d_%H-%M-%S).txt") 2>&1


URL=http://127.0.0.1:8080

echo "===== 1. HTTP ====="
curl -i "$URL/"

echo "===== 2. ROUND ROBIN ====="
for i in {1..9}; do
    curl -sS -D - -o /dev/null "$URL/" |
        grep -i "X-Upstream-Id"
done

echo "===== 3. CONCORRENCIA ====="
seq 1 20 | xargs -P 8 -I {} \
    curl -fsS -o /dev/null -w "%{http_code}\n" "$URL/"

echo "===== 4. UPLOAD E DOWNLOAD ====="
dd if=/dev/urandom of=/tmp/proxy-original.bin bs=1M count=10

curl -fS -T /tmp/proxy-original.bin "$URL/files/test.bin"
curl -fS "$URL/files/test.bin" -o /tmp/proxy-recebido.bin

sha256sum /tmp/proxy-original.bin /tmp/proxy-recebido.bin

echo "===== 5. ARQUIVO INEXISTENTE ====="
curl -i "$URL/files/inexistente.bin"

echo "===== 6. HEALTH CHECK ====="
docker compose stop upstream-b
sleep 7

for i in {1..6}; do
    curl -sS -D - -o /dev/null "$URL/" |
        grep -i "X-Upstream-Id"
done

echo "===== 7. RECUPERACAO ====="
docker compose start upstream-b
sleep 7

for i in {1..6}; do
    curl -sS -D - -o /dev/null "$URL/" |
        grep -i "X-Upstream-Id"
done


for c in 1 2 4 8 16 32 64 128; do
    echo "===== CONCURRENCY: $c ====="
    hey -n 10000 -c "$c" -disable-keepalive \
        http://127.0.0.1:8080/
done

# echo "===== 8. TODOS OS TESTES AUTOMATIZADOS ====="
# cargo test

