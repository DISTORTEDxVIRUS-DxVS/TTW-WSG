using System;
using System.IO;
using System.Text;
using System.Collections.Generic;
using System.Collections.Concurrent;
using System.Security.Cryptography;
using System.Threading.Tasks;

// Private fresh destinations and trusted plans only. The worker supplies counts,
// never a Windows path or the expected bytes of a digest.
public sealed class WindowsReadback : IDisposable {
    sealed class Item {
        public string Path;
        public long Length;
        public byte[] Digest;
    }
    sealed class Archive {
        public List<Item> Files = new List<Item>();
        public int Sent;
        public bool Staged;
    }
    readonly Dictionary<string,Archive> archives = new Dictionary<string,Archive>();
    readonly BlockingCollection<ArraySegment<Item>> queue = new BlockingCollection<ArraySegment<Item>>(32);
    readonly Task<int>[] readers = new Task<int>[4];
    readonly ConcurrentQueue<Exception> errors = new ConcurrentQueue<Exception>();
    int expected, pending = -1;
    bool disposed;

    public WindowsReadback(string plans, string root) {
        if (!Path.IsPathFullyQualified(root) || Path.Exists(root))
            throw new IOException("Need a fresh absolute destination");
        for (int i=0; i<19; i++) {
            string name = i==18 ? "SALVO2.wsg" : i==17 ? "TTW.wsg" : $"part{i:D2}.wsg";
            var archive = new Archive();
            archives.Add(name, archive);
            using var file = File.OpenRead(Path.Combine(plans,name+".plan"));
            using var r = new BinaryReader(file);
            if (Encoding.ASCII.GetString(r.ReadBytes(8))!="WSGPLN03") throw new InvalidDataException(name);
            file.Position=48;
            long dict = r.ReadInt64();
            if (dict<0 || dict>file.Length-file.Position) throw new InvalidDataException(name);
            file.Position+=dict;
            long frames = r.ReadInt64();
            if (frames<1 || frames>1000000) throw new InvalidDataException(name);
            file.Position+=frames*72;
            long groups = r.ReadInt64();
            if (groups<0) throw new InvalidDataException(name);
            for (long g=0;g<groups;g++) {
                r.ReadInt64();
                long len=r.ReadInt64(), dir=r.ReadInt64(), copies=r.ReadInt64();
                if (len<0 || dir<0 || dir>1 || copies<1) throw new InvalidDataException(name);
                byte[] digest=r.ReadBytes(32);
                for (long j=0;j<copies;j++) {
                    long n=r.ReadInt64();
                    if (n<=0 || n>131072 || n>file.Length-file.Position) throw new InvalidDataException(name);
                    string key=new UTF8Encoding(false,true).GetString(r.ReadBytes((int)n));
                    foreach (string part in key.Split('/'))
                        if (part.Length==0 || part=="." || part==".." || part.Contains(':') ||
                            part.Contains('\\') || part.Contains('\0') || part.EndsWith(".") || part.EndsWith(" "))
                            throw new InvalidDataException("Invalid path in "+name);
                    if (dir==0) archive.Files.Add(new Item {
                        Path=Path.Combine(root,name,key.Replace('/','\\')), Length=len, Digest=digest
                    });
                }
            }
            if (file.Position!=file.Length) throw new InvalidDataException(name);
            expected=checked(expected+archive.Files.Count);
        }
        for (int i=0;i<readers.Length;i++)
            readers[i]=Task.Factory.StartNew(Read,TaskCreationOptions.LongRunning);
    }
    int Read() {
        int count=0;
        byte[] buf=new byte[1024*1024];
        using var hash=IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        foreach (var batch in queue.GetConsumingEnumerable()) {
            if (!errors.IsEmpty) continue;
            try {
                foreach (var item in batch) {
                    using var f=new FileStream(item.Path,FileMode.Open,FileAccess.Read,FileShare.Read,1,FileOptions.SequentialScan);
                    long length=0;
                    int n;
                    while ((n=f.Read(buf,0,buf.Length))!=0) {
                        hash.AppendData(buf,0,n);
                        length+=n;
                    }
                    var got=hash.GetHashAndReset();
                    if (length!=item.Length || !got.AsSpan().SequenceEqual(item.Digest)) {
                        using var second=File.OpenRead(item.Path);
                        throw new InvalidDataException($"Windows readback mismatch {item.Path}: {length}/{item.Length} bytes, expected {Convert.ToHexString(item.Digest)}, got {Convert.ToHexString(got)}, second {Convert.ToHexString(SHA256.HashData(second))}");
                    }
                    count++;
                }
            } catch (Exception e) { errors.Enqueue(e); }
        }
        return count;
    }
    public void Accept(string line) {
        if (errors.TryPeek(out var error)) throw error;
        if (pending!=-1) throw new InvalidDataException("Unexpected data after PENDING");
        var fields=line.Split(' ');
        if (fields.Length==2 && fields[0]=="PENDING" && int.Parse(fields[1])==expected) {
            pending=expected;
            return;
        }
        if (fields.Length!=3 || !archives.TryGetValue(fields[1],out var a) || a.Staged)
            throw new InvalidDataException(line);
        int next=int.Parse(fields[2]);
        if (fields[0]=="STAGED" && next==a.Sent && next==a.Files.Count) {
            a.Staged=true;
            return;
        }
        if (fields[0]!="CLOSED" || next<=a.Sent || next>a.Files.Count || next-a.Sent>128)
            throw new InvalidDataException(line);
        queue.Add(new ArraySegment<Item>(a.Files.GetRange(a.Sent,next-a.Sent).ToArray()));
        a.Sent=next;
    }
    public int Finish() {
        queue.CompleteAdding();
        Task.WaitAll(readers);
        if (errors.TryPeek(out var error)) throw error;
        foreach (var a in archives.Values) if (!a.Staged) throw new InvalidDataException("Incomplete archive");
        int total=0;
        foreach (var reader in readers) total=checked(total+reader.Result);
        if (pending!=expected || total!=expected) throw new InvalidDataException("Incomplete verification");
        return total;
    }
    public void Dispose() {
        if (disposed) return;
        disposed=true;
        queue.CompleteAdding();
        Task.WaitAll(readers);
        queue.Dispose();
    }
}
