# Fifteen standard-library modules and one package: a script, not a broad dependency surface.
import fcntl
import json
import os
import pty
import select
import shutil
import signal
import struct
import subprocess
import tempfile
import termios
import threading
import time
from http.server import ThreadingHTTPServer
from pathlib import Path

import pyte


def do_something():
    return 1
