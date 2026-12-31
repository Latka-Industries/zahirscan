"""Sample Python fixture for ZahirScan code-structure e2e tests."""

import os
from pathlib import Path


class Greeter:
    """Builds a greeting from a name."""

    def greet(self, name: str) -> str:
        return f"hello {name}"


def load_home() -> Path:
    return Path(os.environ.get("HOME", "."))
