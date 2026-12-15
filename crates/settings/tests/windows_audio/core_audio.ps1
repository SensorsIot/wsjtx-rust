# Windows' own answers about the PC's audio, by its Core Audio interface, for the test of
# TC-044-024. It starts no stream and plays and records nothing.
#
#   list                  each active AudioEndpoint: direction, id, name, container and the device
#                         it belongs to with every device above it, separated by tabs, each in
#                         base64 of its UTF-8; then END
#   watch <root> <stop>   READY, then until the file <stop> stands it looks for audio sessions of
#                         the descendants of the process <root>, itself left out; then OPENED
#                         and the process for each, and END. A session whose process is gone
#                         before its parent is read counts as one of them.
#   open <stop>           opens an output AudioEndpoint without starting it, OPEN and its process,
#                         and holds it until the file <stop> stands
param([string]$mode, [string]$first, [string]$second)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
class DeviceEnumerator { }

[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator {
    [PreserveSig] int EnumAudioEndpoints(int flow, int states, out IMMDeviceCollection devices);
}

[ComImport, Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceCollection {
    [PreserveSig] int GetCount(out uint count);
    [PreserveSig] int Item(uint at, out IMMDevice device);
}

[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice {
    [PreserveSig] int Activate(ref Guid id, int context, IntPtr parameters, [MarshalAs(UnmanagedType.IUnknown)] out object it);
    [PreserveSig] int OpenPropertyStore(int access, out IPropertyStore store);
    [PreserveSig] int GetId([MarshalAs(UnmanagedType.LPWStr)] out string id);
}

[StructLayout(LayoutKind.Sequential)]
struct PropertyKey { public Guid Format; public int Id; }

[StructLayout(LayoutKind.Sequential)]
struct PropVariant { public ushort Type; public ushort A; public ushort B; public ushort C; public IntPtr Value; public IntPtr Rest; }

[ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IPropertyStore {
    [PreserveSig] int GetCount(out uint count);
    [PreserveSig] int GetAt(uint at, out PropertyKey key);
    [PreserveSig] int GetValue(ref PropertyKey key, out PropVariant value);
}

[ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioSessionManager2 {
    [PreserveSig] int GetAudioSessionControl(IntPtr session, int flags, out IntPtr control);
    [PreserveSig] int GetSimpleAudioVolume(IntPtr session, int flags, out IntPtr volume);
    [PreserveSig] int GetSessionEnumerator(out IAudioSessionEnumerator sessions);
}

[ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioSessionEnumerator {
    [PreserveSig] int GetCount(out int count);
    [PreserveSig] int GetSession(int at, [MarshalAs(UnmanagedType.IUnknown)] out object session);
}

[ComImport, Guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioSessionControl2 {
    [PreserveSig] int GetState(out int state);
    [PreserveSig] int GetDisplayName(out IntPtr name);
    [PreserveSig] int SetDisplayName(IntPtr name, IntPtr context);
    [PreserveSig] int GetIconPath(out IntPtr path);
    [PreserveSig] int SetIconPath(IntPtr path, IntPtr context);
    [PreserveSig] int GetGroupingParam(out Guid group);
    [PreserveSig] int SetGroupingParam(IntPtr group, IntPtr context);
    [PreserveSig] int RegisterAudioSessionNotification(IntPtr events);
    [PreserveSig] int UnregisterAudioSessionNotification(IntPtr events);
    [PreserveSig] int GetSessionIdentifier(out IntPtr id);
    [PreserveSig] int GetSessionInstanceIdentifier(out IntPtr id);
    [PreserveSig] int GetProcessId(out uint process);
}

[ComImport, Guid("1CB9AD4C-DBFA-4C32-B178-C2F568A703B2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioClient {
    [PreserveSig] int Initialize(int shareMode, int flags, long buffer, long period, IntPtr format, IntPtr session);
    [PreserveSig] int GetBufferSize(out uint frames);
    [PreserveSig] int GetStreamLatency(out long latency);
    [PreserveSig] int GetCurrentPadding(out uint frames);
    [PreserveSig] int IsFormatSupported(int shareMode, IntPtr format, out IntPtr closest);
    [PreserveSig] int GetMixFormat(out IntPtr format);
}

public static class CoreAudio {
    const int Active = 1, AllContexts = 23, Render = 0, Capture = 1;

    static void Ok(int result) { Marshal.ThrowExceptionForHR(result); }

    static List<IMMDevice> Devices(int flow) {
        IMMDeviceCollection found;
        Ok(((IMMDeviceEnumerator)new DeviceEnumerator()).EnumAudioEndpoints(flow, Active, out found));
        uint n;
        Ok(found.GetCount(out n));
        List<IMMDevice> devices = new List<IMMDevice>();
        for (uint i = 0; i < n; i++) {
            IMMDevice device;
            Ok(found.Item(i, out device));
            devices.Add(device);
        }
        return devices;
    }

    static string Property(IMMDevice device, string format, int id) {
        IPropertyStore store;
        Ok(device.OpenPropertyStore(0, out store));
        PropertyKey key = new PropertyKey();
        key.Format = new Guid(format);
        key.Id = id;
        PropVariant value;
        Ok(store.GetValue(ref key, out value));
        if (value.Type == 31) return Marshal.PtrToStringUni(value.Value);
        if (value.Type == 72) return ((Guid)Marshal.PtrToStructure(value.Value, typeof(Guid))).ToString("B");
        return "";
    }

    static string Name(IMMDevice device) {
        return Property(device, "a45c254e-df1c-4efd-8020-67d146a850e0", 14);
    }

    static string Field(string text) { return Convert.ToBase64String(Encoding.UTF8.GetBytes(text)); }

    static void Say(string line) { Console.Out.WriteLine(line); Console.Out.Flush(); }

    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
    static extern int CM_Locate_DevNodeW(out uint node, string id, int flags);
    [DllImport("cfgmgr32.dll")]
    static extern int CM_Get_Parent(out uint parent, uint node, int flags);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
    static extern int CM_Get_Device_IDW(uint node, StringBuilder id, int length, int flags);

    // The instance ids of the device and of each device above it, each on a line.
    static string Chain(string device) {
        string id = device.StartsWith("{") ? device.Substring(device.IndexOf('.') + 1) : device;
        uint node;
        if (CM_Locate_DevNodeW(out node, id, 0) != 0) return id;
        List<string> chain = new List<string>();
        do {
            StringBuilder text = new StringBuilder(260);
            if (CM_Get_Device_IDW(node, text, text.Capacity, 0) != 0) break;
            chain.Add(text.ToString());
        } while (CM_Get_Parent(out node, node, 0) == 0);
        return string.Join("\n", chain.ToArray());
    }

    public static void List() {
        foreach (int flow in new int[] { Render, Capture }) {
            foreach (IMMDevice device in Devices(flow)) {
                string id;
                Ok(device.GetId(out id));
                Say(string.Join("\t", new string[] {
                    Field(flow == Capture ? "input" : "output"), Field(id), Field(Name(device)),
                    Field(Property(device, "8c7ed206-3f8a-4827-b3ab-ae9e1faefc6c", 2)),
                    Field(Chain(Property(device, "b3f8fa53-0004-438e-9003-51a46e139bfc", 2))) }));
            }
        }
        Say("END");
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct ProcessEntry {
        public uint Size; public uint Usage; public uint Id; public IntPtr Heap; public uint Module;
        public uint Threads; public uint Parent; public int Priority; public uint Flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string File;
    }
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint process);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, EntryPoint = "Process32FirstW")]
    static extern bool Process32First(IntPtr snapshot, ref ProcessEntry entry);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, EntryPoint = "Process32NextW")]
    static extern bool Process32Next(IntPtr snapshot, ref ProcessEntry entry);
    [DllImport("kernel32.dll")]
    static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll")]
    static extern uint GetCurrentProcessId();

    static Dictionary<uint, uint> Parents() {
        Dictionary<uint, uint> parents = new Dictionary<uint, uint>();
        IntPtr snapshot = CreateToolhelp32Snapshot(2, 0);
        ProcessEntry entry = new ProcessEntry();
        entry.Size = (uint)Marshal.SizeOf(typeof(ProcessEntry));
        for (bool more = Process32First(snapshot, ref entry); more; more = Process32Next(snapshot, ref entry))
            parents[entry.Id] = entry.Parent;
        CloseHandle(snapshot);
        return parents;
    }

    static bool Descends(uint process, uint root) {
        Dictionary<uint, uint> parents = Parents();
        if (!parents.ContainsKey(process)) return true;
        for (int i = 0; i < 64; i++) {
            if (process == root) return true;
            if (!parents.TryGetValue(process, out process)) return false;
        }
        return false;
    }

    public static void Watch(uint root, string stop) {
        Guid wanted = typeof(IAudioSessionManager2).GUID;
        List<IAudioSessionManager2> managers = new List<IAudioSessionManager2>();
        foreach (int flow in new int[] { Render, Capture }) {
            foreach (IMMDevice device in Devices(flow)) {
                object manager;
                Ok(device.Activate(ref wanted, AllContexts, IntPtr.Zero, out manager));
                managers.Add((IAudioSessionManager2)manager);
            }
        }
        Dictionary<uint, bool> seen = new Dictionary<uint, bool>();
        seen[0] = false;
        seen[GetCurrentProcessId()] = false;
        bool first = true;
        for (bool last = false; ; ) {
            foreach (IAudioSessionManager2 manager in managers) {
                IAudioSessionEnumerator sessions;
                Ok(manager.GetSessionEnumerator(out sessions));
                int n;
                Ok(sessions.GetCount(out n));
                for (int i = 0; i < n; i++) {
                    object session;
                    if (sessions.GetSession(i, out session) < 0) continue;
                    uint process;
                    ((IAudioSessionControl2)session).GetProcessId(out process);
                    Marshal.ReleaseComObject(session);
                    if (seen.ContainsKey(process)) continue;
                    // A session that stood before the watch and whose process is gone is another's.
                    seen[process] = Descends(process, root) && !(first && !Parents().ContainsKey(process));
                }
                Marshal.ReleaseComObject(sessions);
            }
            if (first) { Say("READY"); first = false; }
            if (last) break;
            last = File.Exists(stop);
            Thread.Sleep(20);
        }
        foreach (KeyValuePair<uint, bool> one in seen) if (one.Value) Say("OPENED " + one.Key);
        Say("END");
    }

    public static void Open(string stop) {
        foreach (IMMDevice device in Devices(Render)) {
            // The radio's own AudioEndpoint is left alone.
            if (Name(device).Contains("CODEC")) continue;
            Guid wanted = typeof(IAudioClient).GUID;
            object it;
            if (device.Activate(ref wanted, AllContexts, IntPtr.Zero, out it) < 0) continue;
            IAudioClient client = (IAudioClient)it;
            IntPtr format;
            if (client.GetMixFormat(out format) < 0) continue;
            if (client.Initialize(0, 0, 10000000, 0, format, IntPtr.Zero) < 0) continue;
            Say("OPEN " + GetCurrentProcessId());
            while (!File.Exists(stop)) Thread.Sleep(20);
            GC.KeepAlive(client);
            return;
        }
        throw new Exception("no output AudioEndpoint opens");
    }
}
'@
switch ($mode) {
    'list' { [CoreAudio]::List() }
    'watch' { [CoreAudio]::Watch([uint32]$first, $second) }
    'open' { [CoreAudio]::Open($first) }
    default { throw "no mode '$mode'" }
}
