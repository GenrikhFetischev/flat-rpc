from concurrent.futures import ThreadPoolExecutor

with ThreadPoolExecutor(1) as pool, Popen(responder, stdout=PIPE, text=True) as host:
    try:
        url = pool.submit(host.stdout.readline).result(timeout=10).strip()
        if not url.startswith("ws://127.0.0.1:"):
            raise RuntimeError("Responder failed to start")
        run([*caller, url], check=True, timeout=15)
    finally:
        host.kill()
