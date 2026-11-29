import os
from secrets import token_hex

try:
    descriptor = os.open(".env.local", os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
except FileExistsError:
    pass
else:
    with os.fdopen(descriptor, "w", encoding="ascii") as env:
        env.write(f"MAISON_POSTGRES_PASSWORD={token_hex(32)}\n")
