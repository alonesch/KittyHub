"""Read the Attack Shark V6 profile over its 2.4 GHz receiver on Windows."""

import argparse
import sys
import time

VID = 0x1D57
PID = 0xFA60
CONFIG_INTERFACE = 2
PROFILE_REQUEST = bytes.fromhex("A0 0A 80 00 01 00 00 00")
# Codes observed for the factory settings and the controlled DPI edits.
DPI_BY_STAGE = (
    {0x12: 800, 0x13: 850, 0x15: 900, 0x17: 1000},
    {0x25: 1600, 0x26: 1650},
    {0x38: 2400, 0x39: 2450},
    {0x46: 3000, 0x4B: 3200, 0x4D: 3300},
    {0xBC: 8000, 0xBF: 8150},
    {0xC7: 25000, 0x8D: 24000},
)
POLLING_RATES = {0x01: 1000, 0x02: 500, 0x04: 250, 0x08: 125}
PROFILE_READY = bytes.fromhex("A0 01 00 00 00 00 00 00")


def wait_for_report(device, request):
    # A fresh request lets the receiver retry the exchange with the mouse.
    for _ in range(3):
        if device.send_feature_report(request) < len(request):
            raise OSError("Solicitação de leitura incompleta.")

        time.sleep(0.5)
        for _ in range(4):
            status = bytes(device.get_feature_report(0xA0, 8))
            if status == PROFILE_READY:
                return
            if status != b"\xa0" + bytes(7):
                raise OSError(f"Status inesperado: {status.hex(' ')}")
            time.sleep(0.2)

    raise OSError("O receptor retornou 0x00 após três solicitações de leitura.")


def read_profile(device):
    wait_for_report(device, PROFILE_REQUEST)
    profile = bytes(device.get_feature_report(0x0A, 128))
    if len(profile) != 128 or profile[0] != 0x0A:
        raise OSError(f"Relatório 0x0A inválido: {profile.hex(' ')}")
    return profile


def read_timing_settings(profile):
    deep_sleep_minutes = (profile[56] & 0xF0) | (profile[57] >> 4)
    return profile[61] / 2, deep_sleep_minutes, profile[62] * 2


def show_profile(profile):
    rate = POLLING_RATES.get(profile[3])
    rate_label = f"{rate} Hz" if rate is not None else "taxa desconhecida"
    sleep, deep_sleep, response = read_timing_settings(profile)
    active_stage = profile[26]
    active_label = f"Estágio {active_stage}" if 1 <= active_stage <= 6 else "estágio desconhecido"
    dpi_fields = []
    for stage, known_values in enumerate(DPI_BY_STAGE, start=1):
        position = 10 + stage
        dpi = known_values.get(profile[position - 1])
        mask = 1 << (stage - 1)
        range_bits = tuple(bool(profile[offset] & mask) for offset in (8, 9))
        if range_bits != (dpi == 24000, dpi == 25000):
            dpi = None
        value = f"{dpi} DPI" if dpi is not None else "DPI ainda não mapeado"
        if stage == active_stage:
            value += " (ativo)"
        dpi_fields.append((position, position, f"DPI estágio {stage}", value))

    # Positions shown to the user start at 1 and include the report ID.
    toggle_labels = {0: "Desligado", 1: "Ligado"}
    fields = (
        (1, 1, "ID do relatório", "perfil"),
        (2, 3, "Bytes sem rótulo", ""),
        (4, 4, "Polling rate", rate_label),
        (5, 5, "Bytes sem rótulo", ""),
        (6, 6, "Angle Snap", toggle_labels.get(profile[5], "estado desconhecido")),
        (7, 7, "Ripple Control", toggle_labels.get(profile[6], "estado desconhecido")),
        (8, 10, "Bytes sem rótulo", ""),
        *dpi_fields,
        (17, 26, "Bytes sem rótulo", ""),
        (27, 27, "Estágio ativo", active_label),
        (28, 56, "Bytes sem rótulo", ""),
        (57, 58, "Deep Sleep", f"{deep_sleep} min"),
        (59, 61, "Bytes sem rótulo", ""),
        (62, 62, "Sleep", f"{sleep:g} min"),
        (63, 63, "Key Response Time", f"{response} ms"),
        (64, 128, "Bytes sem rótulo", ""),
    )

    print(f"\nRelatório 0x0A ({len(profile)} bytes)")
    for start, end, label, value in fields:
        position = f"{start:3}" if start == end else f"{start:3}–{end}"
        raw = profile[start - 1:end].hex(" ").upper()
        if value:
            print(f"  {position:<9} {label:<23} {raw:<6} {value}")
        else:
            print(f"  {position:<9} {label}")
            for offset in range(start - 1, end, 16):
                chunk = profile[offset:min(offset + 16, end)]
                print(f"            {chunk.hex(' ').upper()}")


def set_polling(device, code):
    rate = POLLING_RATES[code]
    report = bytes((0x06, 0x09, 0x01, code, 0xFF - code, 0, 0, 0, 0))
    if device.send_feature_report(report) < len(report):
        raise OSError(f"Gravação de {rate} Hz incompleta.")
    time.sleep(0.5)
    profile = read_profile(device)
    actual = profile[3]
    if actual != code:
        raise OSError(f"Esperava {rate} Hz, mas o receptor retornou 0x{actual:02X}.")
    return profile


def test_polling(device, original):
    if original not in (0x01, 0x02):
        raise OSError("Para este teste, comece em 1000 Hz ou 500 Hz.")
    target = 0x02 if original == 0x01 else 0x01
    print(f"Taxa original: {POLLING_RATES[original]} Hz")
    try:
        set_polling(device, target)
        print(f"Gravação confirmada: {POLLING_RATES[target]} Hz")
    finally:
        try:
            set_polling(device, original)
        except OSError as error:
            raise OSError(
                f"Restaure {POLLING_RATES[original]} Hz no app oficial. "
                f"O leitor não confirmou a restauração: {error}"
            ) from error
        print(f"Restauração confirmada: {POLLING_RATES[original]} Hz")


def build_dpi_report(config):
    return bytes.fromhex("04 38 01") + config + bytes((0x0F, sum(config) & 0xFF)) + bytes(4)


def set_config_field(device, profile, position, value, *, range_bits=None):
    config = profile[5:52]
    if sum(config) & 0xFF != profile[53]:
        raise OSError("Byte de verificação do perfil não confere. Nenhuma gravação foi feita.")
    expected = bytearray(config)
    expected[position] = value
    if range_bits is not None:
        mask = 1 << (position - 5)
        for offset, bit in zip((3, 4), range_bits):
            expected[offset] = (expected[offset] & ~mask) | (mask if bit else 0)
    expected = bytes(expected)
    report = build_dpi_report(expected)
    if device.send_feature_report(report) < len(report):
        raise OSError("Gravação incompleta.")
    time.sleep(0.5)
    current = read_profile(device)
    if current[3:52] != profile[3:5] + expected or current[53] != report[51]:
        raise OSError("A configuração lida após a gravação não corresponde ao esperado.")
    return current


def set_dpi_stage(device, profile, stage, dpi):
    known_values = DPI_BY_STAGE[stage - 1]
    code = next((code for code, value in known_values.items() if value == dpi), None)
    if code is None:
        raise OSError(f"DPI {dpi} não mapeado para estágio {stage}. Valores: {sorted(known_values.values())}.")
    mask = 1 << (stage - 1)
    current_range = tuple(bool(profile[offset] & mask) for offset in (8, 9))
    expected_range = (dpi == 24000, dpi == 25000) if stage == 6 else (False, False)
    if stage != 6 and any(current_range):
        raise OSError("O estágio atual usa uma faixa que ainda não foi mapeada.")
    if stage == 6:
        known_ranges = {0x8D: (True, False), 0xC7: (False, True)}
        if known_ranges.get(profile[15]) != current_range:
            raise OSError("A faixa atual do estágio 6 não corresponde às amostras capturadas.")
    return set_config_field(device, profile, 4 + stage, code, range_bits=expected_range)


def test_config_change(device, profile, position, value, changed_label, original_label):
    original = profile[5 + position]
    if sum(profile[5:52]) & 0xFF != profile[53]:
        raise OSError("Byte de verificação do perfil não confere. Nenhuma gravação foi feita.")
    try:
        set_config_field(device, profile, position, value)
        print(f"Gravação confirmada: {changed_label}")
    finally:
        try:
            set_config_field(device, profile, position, original)
        except OSError as error:
            raise OSError(f"Confira {original_label} no app oficial. Restauração não confirmada: {error}") from error
        print(f"Restauração confirmada: {original_label}")


def test_dpi(device, profile):
    if profile[10] != 0x12 or profile[26] != 0x02:
        raise OSError("Comece com 800 DPI no estágio 1 e com o estágio 2 ativo.")
    test_config_change(device, profile, 5, 0x13, "estágio 1 em 850 DPI", "estágio 1 em 800 DPI")


def test_sensor(device, profile, sensor):
    position, label = {"angle": (0, "Angle Snap"), "ripple": (1, "Ripple Control")}[sensor]
    original = profile[5 + position]
    if original not in (0, 1):
        raise OSError(f"Estado de {label} desconhecido. Nenhuma gravação foi feita.")
    states = ("desligado", "ligado")
    updated = 1 - original
    test_config_change(device, profile, position, updated,
                       f"{label} {states[updated]}", f"{label} {states[original]}")


def build_timing_report(config):
    checksum = sum(config[1:]) & 0xFF
    return bytes.fromhex("05 0F 01") + config + bytes((1, checksum, 0, 0))


def set_timing(device, profile, **changes):
    config = profile[55:63]
    if profile[54] != 0x0F or build_timing_report(config)[12] != profile[63]:
        raise OSError("A configuração de tempos não confere. Nenhuma gravação foi feita.")

    expected = bytearray(config)
    if "key" in changes:
        expected[7] = changes["key"] // 2
    if "sleep" in changes:
        expected[6] = int(changes["sleep"] * 2)
    if "deep_sleep" in changes:
        minutes = changes["deep_sleep"]
        expected[1] = (expected[1] & 0x0F) | (minutes & 0xF0)
        expected[2] = (expected[2] & 0x0F) | ((minutes & 0x0F) << 4)
    expected = bytes(expected)
    report = build_timing_report(expected)
    if device.send_feature_report(report) < len(report):
        raise OSError("Gravação da configuração de tempos incompleta.")
    time.sleep(0.5)
    current = read_profile(device)
    if current[55:64] != expected + bytes((report[12],)):
        raise OSError("Os tempos lidos após a gravação não correspondem ao esperado.")
    return current


def test_key_response(device, profile):
    original = profile[62] * 2
    if original not in (4, 6):
        raise OSError("Comece com Key Response Time em 4 ou 6 ms.")
    target = 10 - original

    try:
        set_timing(device, profile, key=target)
        print(f"Gravação confirmada: Key Response Time em {target} ms")
    finally:
        try:
            set_timing(device, profile, key=original)
        except OSError as error:
            raise OSError(f"Confira {original} ms no app oficial. Restauração não confirmada: {error}") from error
        print(f"Restauração confirmada: Key Response Time em {original} ms")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--test-polling", action="store_true", help="Alternar 1000/500 Hz e restaurar a taxa original.")
    mode.add_argument("--test-dpi", action="store_true", help="Testar 800/850 DPI no perfil atual.")
    mode.add_argument("--test-sensor", choices=("angle", "ripple"), help="Alternar um ajuste do sensor e restaurá-lo.")
    mode.add_argument("--test-key", action="store_true", help="Alternar 4/6 ms e restaurar o tempo original.")
    mode.add_argument("--set-key", type=int, choices=range(4, 51, 2), metavar="MS",
                      help="Gravar e manter um tempo par de 4 a 50 ms.")
    mode.add_argument("--set-polling", type=int, choices=POLLING_RATES.values())
    mode.add_argument("--set-dpi", type=int, metavar="DPI", help="Gravar um valor já mapeado no estágio escolhido.")
    mode.add_argument("--set-active-stage", type=int, choices=range(1, 7),
                      help="Selecionar o estágio ativo sem editar os valores de DPI.")
    parser.add_argument("--dpi-stage", type=int, choices=range(1, 7), default=1)
    mode.add_argument("--set-angle", choices=("on", "off"))
    mode.add_argument("--set-ripple", choices=("on", "off"))
    mode.add_argument("--set-sleep", type=float, choices=(0.5, 1, 5), metavar="MIN")
    mode.add_argument("--set-deep-sleep", type=int, choices=(8, 9, 10, 11, 19, 60), metavar="MIN")
    mode.add_argument("--list", action="store_true", help="Apenas listar coleções HID.")
    parser.add_argument("--init", action="store_true", help="Reproduzir as consultas iniciais do app oficial.")
    args = parser.parse_args()
    write_test = args.test_polling or args.test_dpi or args.test_sensor or args.test_key

    timing_changes = {
        name: value for name, value in
        (("key", args.set_key), ("sleep", args.set_sleep), ("deep_sleep", args.set_deep_sleep))
        if value is not None
    }
    write_set = any(value is not None for value in (
        args.set_polling, args.set_dpi, args.set_active_stage, args.set_angle, args.set_ripple,
    )) or bool(timing_changes)

    try:
        import hid
    except ImportError:
        print("Instale a dependência com: py -m pip install hidapi", file=sys.stderr)
        return 1

    candidates = []
    for item in hid.enumerate(VID, PID):
        interface = item["interface_number"]
        path = item["path"]
        usage_page = item["usage_page"]
        usage = item["usage"]
        print(f"Interface {interface} | Usage page 0x{usage_page:04X} "
              f"| Usage 0x{usage:04X} | {path!r}")
        if interface == CONFIG_INTERFACE or b"&mi_02" in path.lower():
            candidates.append(item)

    if not candidates:
        print("Nenhuma coleção MI_02 do receptor 1D57:FA60 encontrada.", file=sys.stderr)
        return 1
    if args.list:
        return 0

    # The Windows capture identified MI_02 Col04 as the configuration collection.
    candidates = [item for item in candidates if (item["usage_page"], item["usage"]) == (0x000B, 0)]
    for item in candidates:
        path = item["path"]
        device = hid.device()
        try:
            device.open_path(path)
            if args.init:
                for report_id, length in ((0x0C, 10), (0x0B, 8)):
                    request = bytes((0xA0, report_id, length, 0, 0, 0, 0, 0))
                    print(f"Consulta inicial: 0x{report_id:02X}")
                    wait_for_report(device, request)
                    response = bytes(device.get_feature_report(report_id, length))
                    if len(response) != length or response[0] != report_id:
                        raise OSError(f"Resposta inicial inválida: {response.hex(' ')}")
            profile = read_profile(device)
            if args.test_polling:
                test_polling(device, profile[3])
            if args.test_dpi:
                test_dpi(device, profile)
            if args.test_sensor:
                test_sensor(device, profile, args.test_sensor)
            if args.test_key:
                test_key_response(device, profile)
            if args.set_polling is not None:
                code = next(code for code, rate in POLLING_RATES.items() if rate == args.set_polling)
                profile = set_polling(device, code)
            if args.set_dpi is not None:
                profile = set_dpi_stage(device, profile, args.dpi_stage, args.set_dpi)
            if args.set_active_stage is not None:
                stage = args.set_active_stage
                if not profile[7] & (1 << (stage - 1)):
                    raise OSError(f"O estágio {stage} não está habilitado na máscara do perfil.")
                if stage != profile[26]:
                    # Profile byte 27 is config byte 22 within the 0x04 payload.
                    profile = set_config_field(device, profile, 21, stage)
            if args.set_angle is not None:
                profile = set_config_field(device, profile, 0, int(args.set_angle == "on"))
            if args.set_ripple is not None:
                profile = set_config_field(device, profile, 1, int(args.set_ripple == "on"))
            if timing_changes:
                profile = set_timing(device, profile, **timing_changes)
            if write_set:
                print("Valor relido no receptor após a gravação:")
        except OSError as error:
            print(f"Falha em {path!r}: {error}", file=sys.stderr)
            if write_test or write_set:
                return 1
            continue
        finally:
            device.close()

        print(f"Resposta de {path!r}")
        if write_test:
            print("Perfil lido antes do teste:")
        show_profile(profile)
        return 0

    print("Nenhuma coleção respondeu à leitura do perfil.", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
