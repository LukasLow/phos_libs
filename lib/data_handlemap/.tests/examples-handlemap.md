# Generationengeprüfte Schlüssel mit data:handlemap

```phos
import "phos_libs":data_handlemap as handlemap

def main():
    jobs handlemap:HandleMap[Str, U16] := handlemap:dynamic16()
    zero U16 := 0
    invalid := handlemap:Key(zero)
    old := handlemap:insert(jobs!mut, "Post") || invalid
    sent := handlemap:remove(jobs!mut, old) || "fehlt"
    fresh := handlemap:insert(jobs!mut, "Paket") || invalid
    print(sent, handlemap:valid(jobs, old))
    missing := handlemap:get(jobs, old) || "fehlt"
    current := handlemap:get(jobs, fresh) || "fehlt"
    print(missing, current, handlemap:size(jobs))
```

```phos
import "phos_libs":data_handlemap as handlemap

def main():
    result handlemap:HandleMap[Int, U32]? := handlemap:fixed32(1)
    match result!take:
        Some(table):
            _first := handlemap:insert(table!mut, 10)
            second := handlemap:insert(table!mut, 20)
            match second!take:
                Err(value):
                    print("voll", value, handlemap:remaining(table))
                Ok(key):
                    print(key.bits)
            for key in handlemap:keys(table):
                item := handlemap:get(table, key) || -1
                print(item)
        None:
            print("Reservierung fehlgeschlagen")
```
