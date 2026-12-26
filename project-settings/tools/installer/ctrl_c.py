"""Give Ctrl+C to the console of another program, which then ends in order.

Task: end a console program in order
Used by: installer/windows.py, as a process of its own

It leaves its own console for the other one, so it runs apart from the install tool.
"""
import ctypes
import sys


def main(pid):
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.FreeConsole()
    if not kernel.AttachConsole(pid):
        return 1
    kernel.SetConsoleCtrlHandler(None, True)        # this process itself goes on
    return 0 if kernel.GenerateConsoleCtrlEvent(0, 0) else 1


if __name__ == "__main__":
    sys.exit(main(int(sys.argv[1])))
