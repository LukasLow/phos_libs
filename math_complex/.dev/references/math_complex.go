// Standalone math/cmplx baseline for math_complex.hl.
package main

import (
	"fmt"
	"math"
	"math/cmplx"
	"os"
	"time"
)

func main() {
	count := 0
	if len(os.Args) >= 2 {
		switch os.Args[1] {
		case "4096":
			count = 4096
		case "65536":
			count = 65536
		}
	}
	mode := 0
	if len(os.Args) >= 3 {
		for i, op := range []string{"sqrt", "log", "sin", "div", "mul", "direct-sqrt", "direct-div"} {
			if os.Args[2] == op {
				mode = i + 1
			}
		}
	}
	if len(os.Args) == 4 && os.Args[3] == "warm" {
		results := make([]float64, 0, 8)
		for block := 0; block < 10; block++ {
			results = results[:0]
			start := time.Now()
			for repeat := 0; repeat < 8; repeat++ {
				results = append(results, workload(count, mode))
			}
			elapsed := time.Since(start)
			fmt.Println(block, elapsed.Nanoseconds())
			for _, result := range results {
				fmt.Println(result)
			}
		}
		return
	}
	fmt.Println(workload(count, mode))
}

func workload(count, mode int) float64 {
	checksum, position := 0.0, -1.0
	for i := 0; i < count; i++ {
		value := complex(position, 0.75)
		var result complex128
		switch mode {
		case 1:
			result = cmplx.Sqrt(value)
		case 2:
			result = cmplx.Log(value)
		case 3:
			result = cmplx.Sin(value)
		case 4:
			result = value / complex(1.125, position-0.5)
		case 5:
			result = value * complex(1.125, position-0.5)
		case 6:
			result = directSqrt(value)
		case 7:
			result = directDiv(value, complex(1.125, position-0.5))
		default:
			root := cmplx.Sqrt(value)
			angle := cmplx.Log(value)
			wave := cmplx.Sin(value)
			ratio := wave / root
			checksum += real(ratio) + imag(ratio) + real(angle) + imag(angle)
		}
		if mode != 0 {
			checksum += real(result) + imag(result)
		}
		position += 0.001953125
		if position == 1.0 {
			position = -1.0
		}
	}
	return checksum
}

// Controls for the same finite, bounded workload as the Legacy fast paths.
// Fail if a future input would require the scaled fallback.
func direct(z complex128) bool {
	safe := func(x float64) bool {
		a := math.Abs(x)
		return a <= 0x1p128 && (a >= 0x1p-128 || a == 0)
	}
	return safe(real(z)) && safe(imag(z))
}

func directSqrt(z complex128) complex128 {
	if cmplx.IsInf(z) || cmplx.IsNaN(z) || !direct(z) {
		panic("sqrt outside direct range")
	}
	x, y := math.Abs(real(z)), math.Abs(imag(z))
	if x == 0 && y == 0 {
		return complex(0, imag(z))
	}
	radius := math.Sqrt(math.FMA(x, x, y*y))
	major := math.Sqrt(0.5 * (radius + x))
	minor := y / (2 * major)
	if real(z) < 0 {
		return complex(minor, math.Copysign(major, imag(z)))
	}
	return complex(major, math.Copysign(minor, imag(z)))
}

func corrected(a, b, c, d float64) float64 {
	product := b * d
	high := math.FMA(a, c, product)
	low := math.FMA(b, d, -product)
	if low == 0 {
		return high
	}
	return high + low
}

func directDiv(z, w complex128) complex128 {
	if w == 0 || !direct(z) || !direct(w) {
		panic("division outside direct range")
	}
	a, b, c, d := real(z), imag(z), real(w), imag(w)
	norm := corrected(c, d, c, d)
	result := complex(corrected(a, b, c, d)/norm, corrected(b, -a, c, d)/norm)
	if cmplx.IsInf(result) || cmplx.IsNaN(result) {
		panic("non-finite quotient")
	}
	return result
}
