using System;
using System.IO;
using System.IO.Compression;
using System.Collections.Generic;
using System.Linq;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Threading.Tasks;

class Restore {
 static readonly string Root=AppDomain.CurrentDomain.BaseDirectory;
 static string work, dest;
 class Entry {
  public string rel,hash,kind,source;
  public long size,time;
  public string output {get {return Inside(dest,rel);}}
  public Entry(string s){
   var f=s.Split('\t');if(f.Length!=6)throw new InvalidDataException("Invalid catalog");
   rel=f[0];hash=f[1];size=long.Parse(f[2]);time=long.Parse(f[3]);kind=f[4];source=f[5];
  }
 }
 static string Inside(string dir,string rel){
  if(string.IsNullOrEmpty(rel)||Path.IsPathRooted(rel)||rel.Contains(":")||rel.Split('\\','/').Any(x=>x==".."||x=="."||x.Length==0))throw new InvalidDataException(rel);
  string p=Path.GetFullPath(Path.Combine(dir,rel));
  if(!p.StartsWith(Path.GetFullPath(dir).TrimEnd('\\')+"\\",StringComparison.OrdinalIgnoreCase))throw new InvalidDataException(rel);
  return p;
 }
 static void Codec(params string[] args){
  var info=new ProcessStartInfo(Inside(Root,"Codec.exe"),string.Join(" ",args.Select(x=>"\""+x+"\"")));
  info.UseShellExecute=false;
  using(var p=Process.Start(info)){p.WaitForExit();if(p.ExitCode!=0)throw new InvalidDataException("Codec failed for "+args.Last());}
 }
 static string Digest(string file){
  using(var f=new FileStream(file,FileMode.Open,FileAccess.Read,FileShare.Read,4194304,FileOptions.SequentialScan))
  using(var sha=new SHA256Cng())return BitConverter.ToString(sha.ComputeHash(f)).Replace("-","");
 }
 static void Checked(Entry e){
  if(new FileInfo(e.output).Length!=e.size || Digest(e.output)!=e.hash)throw new InvalidDataException("SHA-256 mismatch "+e.rel);
  File.SetLastWriteTimeUtc(e.output,DateTime.FromFileTimeUtc(e.time));
  Console.WriteLine("Verified "+e.rel);
 }
 static void Transfer(Stream src,Stream dst,long count,byte[] buf){
  if(count<0)throw new InvalidDataException();
  while(count>0){
   int take=(int)Math.Min(count,buf.Length),pos=0;
   while(pos<take){int n=src.Read(buf,pos,take-pos);if(n==0)throw new EndOfStreamException();pos+=n;}
   dst.Write(buf,0,take);count-=take;
  }
 }
 static void Zip(string raw,string recipe,string file){
  using(var src=new FileStream(raw,FileMode.Open,FileAccess.Read,FileShare.Read,65536,FileOptions.RandomAccess))
  using(var r=new BinaryReader(File.OpenRead(recipe)))
  using(var dst=new FileStream(file,FileMode.CreateNew,FileAccess.Write,FileShare.None,1048576)){
   byte[] buf=new byte[81920];
   while(true){
    int tag=r.ReadByte();if(tag==255)break;
    long size=r.ReadInt64();
    if(tag==0){Transfer(r.BaseStream,dst,size,buf);continue;}
    src.Position=r.ReadInt64();long expected=r.ReadInt64();long mark=dst.Position;
    if(tag==1)Transfer(src,dst,size,buf);
    else if(tag==2){using(var zip=new DeflateStream(dst,CompressionLevel.Fastest,true))Transfer(src,zip,size,buf);}
    else throw new InvalidDataException();
    if(dst.Position-mark!=expected)throw new InvalidDataException("Deflate mismatch "+file+" at "+mark+" expected "+expected+" got "+(dst.Position-mark));
   }
  }
 }
 static void Rebuild(Entry e){
  var raw=Inside(work,"content.bin");var rec=Inside(work,e.source);
  if(e.rel.EndsWith(".zip"))Zip(raw,rec,e.output);
  else Codec("tar",raw,rec,e.output);
  Checked(e);
 }
 static void Run(string target){
  dest=Path.GetFullPath(target.Trim().Trim('"')).TrimEnd('\\');
  if(!Path.IsPathRooted(dest)||dest.Length<=3||dest.Contains("\"")||dest.Length>140||File.Exists(dest)||Directory.Exists(dest))throw new IOException("Choose a NEW, short destination folder.");
  var entries=File.ReadAllLines(Inside(Root,"Catalog.tsv")).Select(s=>new Entry(s)).ToArray();
  if(entries.Length<1)throw new InvalidDataException("Empty catalog");
  work=Inside(dest,"_restore");
  var drive=new DriveInfo(Path.GetPathRoot(dest));
  if(drive.AvailableFreeSpace<entries.Sum(e=>e.size)+101000000000L)throw new IOException("Allow 240 GiB of free space.");
  Directory.CreateDirectory(work);
  foreach(var e in entries)Directory.CreateDirectory(Path.GetDirectoryName(e.output));
  var extras=Inside(work,"extras.zip");
  Codec("expand",Inside(Root,"Extras.zst"),extras);
  using(var z=ZipFile.OpenRead(extras)){
   foreach(var e in entries.Where(e=>e.kind=="small")){
    z.GetEntry(e.source).ExtractToFile(e.output);
    Checked(e);
   }
   foreach(var e in entries.Where(e=>e.kind=="recipe"))z.GetEntry(e.source).ExtractToFile(Inside(work,e.source));
  }
  File.Delete(extras);
  foreach(var e in entries.Where(e=>e.kind=="base")){
   Console.WriteLine("Copying "+e.rel);
   File.Copy(Inside(Root,e.source),e.output);Checked(e);
  }
  var bin=Inside(work,"content.bin");
  Codec("unpack",Inside(dest,"TTW WSG v2.3.0"),bin);
  if(new FileInfo(bin).Length!=98586843592L)throw new InvalidDataException("Content stream length mismatch");
  Parallel.ForEach(entries.Where(e=>e.kind=="recipe").OrderByDescending(e=>e.size),new ParallelOptions{MaxDegreeOfParallelism=Math.Min(5,Environment.ProcessorCount)},Rebuild);
  foreach(var e in entries.Where(e=>e.kind=="duplicate")){
   File.Copy(Inside(dest,e.source),e.output);Checked(e);
  }
  if(entries.Any(e=>!File.Exists(e.output)))throw new InvalidDataException("Incomplete restoration");
  File.Delete(bin);
  foreach(var e in entries.Where(e=>e.kind=="recipe"))File.Delete(Inside(work,e.source));
  Directory.Delete(work,false);
  Console.WriteLine("SUCCESS. Verified all "+entries.Length+" files against the original SHA-256 hashes.");
 }
 static int Main(string[] args){
  int code=0;
  try{
   Console.WriteLine("TTW WSG | Restore archived releases through 2.3.0");
   if(args.Length==0)Console.Write("Enter a new destination folder on a drive with 240 GiB free: ");
   Run(args.Length==0?Console.ReadLine():args[0]);
  }catch(Exception ex){Console.Error.WriteLine(ex);Console.Error.WriteLine("Restore incomplete. Keep the archive. Do not use partial output.");code=1;}
  if(args.Length==0){Console.WriteLine("Press Enter to exit.");Console.ReadLine();}
  return code;
 }
}
