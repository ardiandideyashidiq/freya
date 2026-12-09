# App replay

Build: `rust/app/target/debug/freya`

Passed: 45/60

Fallback rate: not reported by this build

## Distinct differences

| Cases | Id | Where | Kind |
| ---: | --- | --- | --- |
| 13 | `4892d381` | `stdout` | text |
| 2 | `a5209fc3` | `stderr` | text |
| 1 | `924268b2` | `status` | 1→2 |

## Failing cases

### help-blobs

Arguments: `blobs --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya blob…", got "⟨v⟩endor blob closu…"

stdout:

```diff
- usage: freya blobs [-h] [--hal HAL] [--all] dump [roots ...]
+ vendor blob closure over DT_NEEDED
  
- positional arguments:
-   dump
-   roots       dump-relative ELF paths, e.g. vendor/bin/hw/...
+ Usage: freya blobs [args]...
  
- options:
-   -h, --help  show this help message and exit
-   --hal HAL   add the binaries serving every HAL whose name contains this
-   --all       every served HAL, grouped, shared libs last
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-bringup

Arguments: `bringup --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya brin…", got "⟨k⟩ernel config + s…"

stdout:

```diff
- usage: freya bringup [-h] [--hooks] [-o OUT] ikconfig [elf]
+ kernel config + symtab for GKI bringup
  
- positional arguments:
-   ikconfig       path to extracted ikconfig (bootRE/ikconfig)
-   elf            boot.elf, to also dump .symtab
+ Usage: freya bringup [args]...
  
- options:
-   -h, --help     show this help message and exit
-   --hooks        list vh/rvh hook names
-   -o, --out OUT  kallsyms output path
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-decrypt

Arguments: `decrypt --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya decr…", got "⟨d⟩ecrypt a blob"

stdout:

```diff
- usage: freya decrypt [-h] [-k KEY] [--iv IV] [-m {cbc,ecb,ctr,cfb}]
-                      [-F {xenc,encry-mnn}] [-o OUT]
-                      file
+ decrypt a blob
  
- positional arguments:
-   file
+ Usage: freya decrypt [args]...
  
- options:
-   -h, --help            show this help message and exit
-   -k, --key KEY         hex key
-   --iv IV               hex IV (default 16 zero bytes)
-   -m, --mode {cbc,ecb,ctr,cfb}
-   -F, --format {xenc,encry-mnn}
-                         vendor envelope to strip before decrypt
-   -o, --out OUT
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-dts

Arguments: `dts --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya dts …", got "⟨d⟩ecompile a dtb, …"

stdout:

```diff
- usage: freya dts [-h] [--compat] [--linux TREE] [--mods DIR] files [files ...]
+ decompile a dtb, list compatible strings
  
- positional arguments:
-   files
+ Usage: freya dts [args]...
  
- options:
-   -h, --help    show this help message and exit
-   --compat      list compatible strings
-   --linux TREE  mainline checkout: tag each compatible bound or VENDOR
-   --mods DIR    stock module dir: name the .ko that drives each compatible
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-hals

Arguments: `hals --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya hals…", got "⟨v⟩endor HALs and t…"

stdout:

```diff
- usage: freya hals [-h] dump
+ vendor HALs and the binaries serving them
  
- positional arguments:
-   dump
+ Usage: freya hals [args]...
  
- options:
-   -h, --help  show this help message and exit
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-hunt

Arguments: `hunt --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya hunt…", got "⟨s⟩tatic crypto ana…"

stdout:

```diff
- usage: freya hunt [-h] elfs [elfs ...]
+ static crypto analysis of ELFs
  
- positional arguments:
-   elfs
+ Usage: freya hunt [args]...
  
- options:
-   -h, --help  show this help message and exit
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-ident

Arguments: `ident --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya iden…", got "⟨i⟩dentify blobs"

stdout:

```diff
- usage: freya ident [-h] files [files ...]
+ identify blobs
  
- positional arguments:
-   files
+ Usage: freya ident [args]...
  
- options:
-   -h, --help  show this help message and exit
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-info

Arguments: `info --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya info…", got "⟨d⟩evice identity a…"

stdout:

```diff
- usage: freya info [-h] dump
+ device identity across partitions
  
- positional arguments:
-   dump
+ Usage: freya info [args]...
  
- options:
-   -h, --help  show this help message and exit
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-lk

Arguments: `lk --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya lk […", got "⟨M⟩TK LK/bl2_ext im…"

stdout:

```diff
- usage: freya lk [-h] [--summary] image
+ MTK LK/bl2_ext images and panel init tables
  
- positional arguments:
-   image       lk.img, lk partition dump, or a bl2_ext bundle
+ Usage: freya lk [args]...
  
- options:
-   -h, --help  show this help message and exit
-   --summary   table offsets only
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-mods

Arguments: `mods --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya mods…", got "⟨k⟩ernel module inv…"

stdout:

```diff
- usage: freya mods [-h] [--fw] dir
+ kernel module inventory from .modinfo
  
- positional arguments:
-   dir         any dir holding .ko files, e.g. the dump root
+ Usage: freya mods [args]...
  
- options:
-   -h, --help  show this help message and exit
-   --fw        only modules that request firmware
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-panel

Arguments: `panel --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya pane…", got "⟨t⟩race a panel .ko…"

stdout:

```diff
- usage: freya panel [-h] ko [func]
+ trace a panel .ko function (DSI, GPIO, delays)
  
- positional arguments:
-   ko
-   func        function to trace; omit to list them
+ Usage: freya panel [args]...
  
- options:
-   -h, --help  show this help message and exit
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-scan

Arguments: `scan --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya scan…", got "⟨m⟩ap a firmware du…"

stdout:

```diff
- usage: freya scan [-h] [--min-size MIN_SIZE] [--encrypted-only] [--json] dump
+ map a firmware dump
  
- positional arguments:
-   dump
+ Usage: freya scan [args]...
  
- options:
-   -h, --help           show this help message and exit
-   --min-size MIN_SIZE
-   --encrypted-only
-   --json
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### help-strings

Arguments: `strings --help`

at stdout, line 1, column 1, char 0: expected "⟨u⟩sage: freya stri…", got "⟨f⟩iltered ASCII st…"

stdout:

```diff
- usage: freya strings [-h] [-f FILTER] [--min-len MIN_LEN] elf
+ filtered ASCII strings of an ELF
  
- positional arguments:
-   elf
+ Usage: freya strings [args]...
  
- options:
-   -h, --help           show this help message and exit
-   -f, --filter FILTER
-   --min-len MIN_LEN
+ Arguments:
+   [args]...  
+ 
+ Options:
+   -h, --help  Print help
```

### trap-036-strings

Arguments: `strings sample.bin --min 18446744073709551616`

at status (1→2)

status:

```diff
expected exit code 1, got exit code 2
```

at stderr, line 1, column 1, char 0: expected "⟨T⟩raceback (most r…", got "⟨f⟩reya strings: in…"

stderr:

```diff
- Traceback (most recent call last):
-   File "<frozen runpy>", line 201, in _run_module_as_main
-   File "<frozen runpy>", line 87, in _run_code
-   File "/home/rd/Projects/fork/freya/freya/__main__.py", line 7, in <module>
-     sys.exit(main())
-              ~~~~^^
-   File "/home/rd/Projects/fork/freya/freya/cli.py", line 380, in main
-     return args.fn(args)
-            ~~~~~~~^^^^^^
-   File "/home/rd/Projects/fork/freya/freya/cli.py", line 78, in _cmd_strings
-     for off, s in hunt.strings(a.elf, a.filter, a.min_len):
-                   ~~~~~~~~~~~~^^^^^^^^^^^^^^^^^^^^^^^^^^^^
-   File "/home/rd/Projects/fork/freya/freya/hunt.py", line 185, in strings
-     hits = ((off, data[off:off + n]) for off, n in native.strings(data, min_len))
-                                                    ~~~~~~~~~~~~~~^^^^^^^^^^^^^^^
-   File "/home/rd/Projects/fork/freya/freya/native.py", line 219, in strings
-     rx = re.compile(rb"[\x20-\x7e]{%d,}" % max(min_len, 1))
-   File "/usr/lib64/python3.15/re/__init__.py", line 291, in compile
-     return _compile(pattern, flags)
-   File "/usr/lib64/python3.15/re/__init__.py", line 352, in _compile
-     p = _compiler.compile(pattern, flags)
-   File "/usr/lib64/python3.15/re/_compiler.py", line 762, in compile
-     p = _parser.parse(p, flags)
-   File "/usr/lib64/python3.15/re/_parser.py", line 972, in parse
-     p = _parse_sub(source, state, flags & SRE_FLAG_VERBOSE, 0)
-   File "/usr/lib64/python3.15/re/_parser.py", line 459, in _parse_sub
-     itemsappend(_parse(source, state, verbose, nested + 1,
-                 ~~~~~~^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
-                        not nested and not items))
-                        ^^^^^^^^^^^^^^^^^^^^^^^^^
-   File "/usr/lib64/python3.15/re/_parser.py", line 670, in _parse
-     raise OverflowError("the repetition number is too large")
- OverflowError: the repetition number is too large
+ freya strings: invalid arguments (try `freya strings --help`)
```

### unknown-cmd

Arguments: `nope`

at stderr, line 1, column 1, char 0: expected "⟨u⟩sage: freya [-h]…", got "⟨e⟩rror: unrecogniz…"

stderr:

```diff
- usage: freya [-h] [--version] [--no-native]
-              {scan,ident,hunt,strings,decrypt,bringup,dts,lk,panel,mods,hals,blobs,info} ...
- freya: error: argument cmd: invalid choice: 'nope' (choose from 'scan', 'ident', 'hunt', 'strings', 'decrypt', 'bringup', 'dts', 'lk', 'panel', 'mods', 'hals', 'blobs', 'info')
+ error: unrecognized subcommand 'nope'
+ 
+ Usage: freya <COMMAND>
+ 
+ For more information, try '--help'.
```
