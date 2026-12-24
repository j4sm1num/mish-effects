# Effects

What every effect does and the values it takes. The list is made from the descriptions in
`crates/mish-effects`: `MISH_UPDATE_DOCS=1 cargo test -p mish-app --bin mish effect_docs`.

Values outside the range count as its nearest end. All parameters can be animated.

<!-- effects:begin -->

## Colour

### Tint (Тонирование)

In projects: `tint`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Black Becomes | `black` | a colour | 0, 0, 0, alpha 1 |
| White Becomes | `white` | a colour | 1, 1, 1, alpha 1 |
| Amount | `amount` | 0 to 100 % | 100 % |

<!-- effects:end -->
